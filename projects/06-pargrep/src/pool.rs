//! 一个只供 pargrep 使用的线程池。任务经同一条通道入队，结果各走自己的通道。
//!
//! 先读 submit 如何包装闭包，再到 worker 看锁的作用域，最后读 Drop 的关闭顺序。

use std::io;
use std::sync::{Arc, Mutex, mpsc};
use std::thread::{self, JoinHandle};

/// 每个闭包表达式都有自己的类型。装箱后，队列只需认识一种拥有任务的指针。
/// dyn 保留运行时调用的能力。FnOnce() 允许消耗任务，返回 ()。
/// Send 允许跨线程转交，'static 排除依赖提交者栈上局部变量的短期借用。
type Job = Box<dyn FnOnce() + Send + 'static>;

/// 多条线程共享同一个接收端。Arc 管理存活时间，Mutex 让每次只有一个线程取任务。
type Queue = Arc<Mutex<mpsc::Receiver<Job>>>;

/// pub(super) 允许父模块 main.rs 使用这个类型。字段仍由当前模块管理。
pub(super) struct ThreadPool {
    // 只保留这一个发送端。Option 让 drop(&mut self) 能用 None 换出它。
    sender: Option<mpsc::Sender<Job>>,
    workers: Vec<JoinHandle<()>>,
}

impl ThreadPool {
    /// 启动指定数量的工作线程。限制 1 至 64 条，避免没有消费者或误开大量线程。
    pub(super) fn new(size: usize) -> io::Result<Self> {
        // ..= 包含两端，contains 借用要检查的值。前缀 ! 取反，因此 0 和 65 都会被拒绝。
        if !(1..=64).contains(&size) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "线程数应在 1 到 64 之间",
            ));
        }

        // channel 返回一对相连的端点。消息类型由 sender 字段推断为 Job。
        let (sender, receiver) = mpsc::channel();
        let queue = Arc::new(Mutex::new(receiver));
        let mut pool = Self {
            sender: Some(sender),
            workers: Vec::new(),
        };
        // .. 不含右端点。循环执行 size 次，模式 _ 略过每轮编号。
        for _ in 0..size {
            let queue = Arc::clone(&queue);
            // Builder::spawn 允许用 ? 处理系统创建线程失败的情况。
            // pool 已经存在，提前返回也会关闭队列并回收此前启动的线程。
            let handle = thread::Builder::new().spawn(move || worker(queue))?;
            pool.workers.push(handle);
        }
        Ok(pool)
    }

    /// 接受一个不带参数、返回 T 的任务。入队失败时返回错误，成功时返回专属接收端。
    /// 提前释放结果接收端不会撤回已入队的任务。工作线程正常运行时仍执行它并丢弃无人接收的结果。
    pub(super) fn submit<F, T>(&self, task: F) -> io::Result<mpsc::Receiver<T>>
    where
        // F 送去工作线程，T 从工作线程送回来。二者分别要满足跨线程和生命周期约束。
        F: FnOnce() -> T + Send + 'static,
        T: Send + 'static,
    {
        // 这里是结果通道，元素为 T。上面线程池共享的那条任务通道传的是 Job。
        let (reply, receiver) = mpsc::channel();
        // 外层闭包的返回值恒为 ()。内层 task 的 T 只经过各自的结果通道。
        let job: Job = Box::new(move || {
            let value = task();
            // 无界通道不等接收方来取。主线程可能因写入失败而已离开，故忽略发送失败。
            let _ = reply.send(value);
        });
        // 只有 Drop 会拿走发送端，正常借用 &self 期间它一定在。
        // Option::as_ref 借出 Option<&Sender<Job>>，expect 取出引用，发送端仍归池所有。
        let sender = self.sender.as_ref().expect("线程池仍在使用");
        sender
            .send(job)
            .map_err(|_| io::Error::other("任务队列已关闭"))?;
        Ok(receiver)
    }
}

/// 循环接收并执行任务。所有发送端都已释放且队列已空时，recv 返回 Err。
fn worker(queue: Queue) {
    loop {
        let next = {
            // lock 返回的守卫在块尾释放。recv 等待消息时持锁，执行任务时已解锁。
            // 取任务期间若有线程因 panic 使锁中毒，本线程也停止领取工作。
            let Ok(receiver) = queue.lock() else {
                return;
            };
            receiver.recv()
        };
        let Ok(job) = next else {
            return;
        };
        // 调用会消耗这个 Box。其他线程此刻可以领取下一个任务。
        job();
    }
}

impl Drop for ThreadPool {
    /// 关闭任务通道并等待所有工作线程结束。只要工作线程正常执行，退出前会排空队列。
    fn drop(&mut self) {
        // take 把字段替换成 None，drop 函数立刻释放取出的 Option 及其中的发送端。
        // 如果先 join，空闲线程仍会阻塞在 recv 上，双方都无法退出。
        drop(self.sender.take());
        // .. 两端都省略表示完整范围。drain 可变借用向量，交出拥有的句柄供 join 消耗。
        // 若用 iter()，每项只有 &JoinHandle<()>，不能调用要求取得句柄所有权的 join。
        for handle in self.workers.drain(..) {
            // 若线程 panic，相应的结果通道会断开。析构期间继续等待其余线程。
            let _ = handle.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    // 任务的先后由通道控制。超时只用于把潜在的死锁报告为失败。
    const LIMIT: Duration = Duration::from_secs(10);

    #[test]
    fn the_second_worker_can_receive_and_reuse_its_thread_while_the_first_is_busy() {
        let pool = ThreadPool::new(2).unwrap();
        // started 发送 ThreadId 证明任务已经开始。release 只发送 ()，消息到达本身就是放行信号。
        let (started, ready) = mpsc::channel();
        let (release, gate) = mpsc::channel();
        let first = pool
            .submit(move || {
                started.send(thread::current().id()).unwrap();
                let _ = gate.recv();
            })
            .unwrap();
        // recv_timeout 在收到消息、通道断开或达到时限时返回。没有用休眠来假设线程已启动。
        let busy = ready.recv_timeout(LIMIT).unwrap();

        // 第一条线程已经进入任务，且未收到放行消息。如果它仍持有队列锁，下面会超时。
        let second = pool.submit(|| thread::current().id()).unwrap();
        let free = second.recv_timeout(LIMIT).unwrap();
        assert_ne!(busy, free);
        // 收到第二项的结果后才补交第三项。第一项还在等放行，两条线程的工作依然重叠。
        let third = pool.submit(|| thread::current().id()).unwrap();
        assert_eq!(third.recv_timeout(LIMIT).unwrap(), free);

        release.send(()).unwrap();
        first.recv_timeout(LIMIT).unwrap();
    }

    #[test]
    fn drop_drains_pending_work_even_if_the_first_result_is_abandoned() {
        let pool = ThreadPool::new(1).unwrap();
        let (release, gate) = mpsc::channel();
        let first = pool
            .submit(move || {
                let _ = gate.recv();
                1
            })
            .unwrap();
        // 唯一的线程还无法完成第一项。放弃接收结果也不应破坏它处理后续任务的能力。
        drop(first);
        let later = pool.submit(|| String::from("完成")).unwrap();
        release.send(()).unwrap();
        drop(pool);
        // 使用 try_recv 核对析构返回时结果已经就绪，这里不再等待。
        assert_eq!(later.try_recv().unwrap(), "完成");
    }
}
