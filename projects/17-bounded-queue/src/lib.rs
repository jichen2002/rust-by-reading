//! 一个可关闭的多生产者、多消费者 FIFO。
//! 读取顺序为 push、pop、close，最后看 wait 怎样统计正在等待的调用数。

use std::collections::VecDeque;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Condvar, Mutex, MutexGuard};

/// 两个条件都依赖长度和关闭标记，必须在同一把锁下检查和修改。
struct State<T> {
    items: VecDeque<T>,
    closed: bool,
}

/// 队列满时阻塞写入，空时阻塞读取。所有生产者完成后，调用者须显式 close。
/// 排队次序以实际入队为准，不承诺各个等待线程获得锁的顺序。
pub struct BoundedQueue<T> {
    capacity: usize,
    state: Mutex<State<T>>,
    not_full: Condvar,
    not_empty: Condvar,
    waiting: AtomicUsize,
}

impl<T> BoundedQueue<T> {
    /// 容量必须为正。零容量需要发送方与接收方直接交接，本实现不支持这种协议。
    pub fn new(capacity: usize) -> Self {
        assert!(capacity > 0, "队列容量必须为正");
        Self {
            capacity,
            state: Mutex::new(State {
                items: VecDeque::new(),
                closed: false,
            }),
            not_full: Condvar::new(),
            not_empty: Condvar::new(),
            waiting: AtomicUsize::new(0),
        }
    }

    /// 等待空位后移入 value。若关闭发生在入队前，将所有权通过 Err 交还调用者。
    pub fn push(&self, value: T) -> Result<(), T> {
        // lock 成功时返回持锁的 MutexGuard。expect 遇到中毒就 panic，这个队列不尝试恢复。
        // 通过守卫的 DerefMut 可以直接修改 state.items，drop(state) 会释放锁。
        let mut state = self.state.lock().expect("队列锁中毒");
        // 被通知只代表值得重新检查。另一个生产者可能已经抢走空位。
        while !state.closed && state.items.len() == self.capacity {
            state = self.wait(&self.not_full, state);
        }
        if state.closed {
            return Err(value);
        }
        state.items.push_back(value);
        drop(state);
        self.not_empty.notify_one();
        Ok(())
    }

    /// 取出最早入队且尚未被取走的值。关闭后先排空已有元素，此后一直返回 None。
    pub fn pop(&self) -> Option<T> {
        let mut state = self.state.lock().expect("队列锁中毒");
        while !state.closed && state.items.is_empty() {
            state = self.wait(&self.not_empty, state);
        }
        // 此时若为空，说明已经关闭。? 直接返回 None，并释放锁守卫。
        let value = state.items.pop_front()?;
        drop(state);
        self.not_full.notify_one();
        Some(value)
    }

    /// 永久关闭写入。重复调用安全，唤醒所有等待者以便它们重新判断条件。
    pub fn close(&self) {
        // 赋值语句结束时临时的锁守卫释放。通知发送时不再持有队列锁。
        self.state.lock().expect("队列锁中毒").closed = true;
        self.not_full.notify_all();
        self.not_empty.notify_all();
    }

    /// 等待计数的快照，包括刚刚拿回锁但还未减去计数的调用。只能用于观测。
    pub fn waiting(&self) -> usize {
        self.waiting.load(Ordering::Relaxed)
    }

    /// 同一个 'a 把返回守卫与传入守卫所借用的锁关联。等待期间线程会暂时释放锁。
    fn wait<'a>(
        &self,
        condition: &Condvar,
        guard: MutexGuard<'a, State<T>>,
    ) -> MutexGuard<'a, State<T>> {
        // 原子计数不发布队列数据。判断是否可以继续时，调用者始终重新检查锁内状态。
        self.waiting.fetch_add(1, Ordering::Relaxed);
        // guard 按值移入。成功时取回 MutexGuard<'a, State<T>>，'a 跟随原来的锁，
        // 与本次借用 condition 或 &self 的时长分别推断。导读有省掉 'a 的失败对照。
        let result = condition.wait(guard);
        self.waiting.fetch_sub(1, Ordering::Relaxed);
        result.expect("队列锁中毒")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::thread;
    use std::time::{Duration, Instant};

    // 先等到调用者确实进入等待区，再执行唤醒操作。超时只给失败路径兜底。
    fn wait_for<T>(queue: &BoundedQueue<T>, count: usize) {
        // Instant 是单调时钟上的时间点，elapsed 返回经过的 Duration，不依赖日历时间。
        let start = Instant::now();
        while queue.waiting() != count {
            if start.elapsed() > Duration::from_secs(10) {
                queue.close();
                panic!("等待线程未到齐");
            }
            // 向调度器让出执行机会，不保证哪条线程接着运行。进度仍由上方计数判断。
            thread::yield_now();
        }
    }

    #[test]
    fn full_queue_resumes_after_pop() {
        let queue = BoundedQueue::new(1);
        queue.push(1).unwrap();
        thread::scope(|scope| {
            let writer = scope.spawn(|| queue.push(2));
            wait_for(&queue, 1);
            assert_eq!(queue.pop(), Some(1));
            // 第一层 unwrap 检查线程是否正常返回，第二层检查 push 是否成功交付 2。
            writer.join().unwrap().unwrap();
        });
        queue.close();
        assert_eq!(queue.pop(), Some(2));
        assert_eq!(queue.pop(), None);
    }

    #[test]
    fn close_wakes_all_writers_and_returns_their_values() {
        let queue = BoundedQueue::new(1);
        queue.push("保留").unwrap();
        thread::scope(|scope| {
            let a = scope.spawn(|| queue.push("A"));
            let b = scope.spawn(|| queue.push("B"));
            wait_for(&queue, 2);
            queue.close();
            assert_eq!(a.join().unwrap(), Err("A"));
            assert_eq!(b.join().unwrap(), Err("B"));
        });
        queue.close();
        assert_eq!(queue.pop(), Some("保留"));
        assert_eq!(queue.pop(), None);
        assert_eq!(queue.waiting(), 0);
    }

    #[test]
    fn close_wakes_empty_readers() {
        let queue = BoundedQueue::<String>::new(2);
        thread::scope(|scope| {
            let a = scope.spawn(|| queue.pop());
            let b = scope.spawn(|| queue.pop());
            wait_for(&queue, 2);
            queue.close();
            assert_eq!(a.join().unwrap(), None);
            assert_eq!(b.join().unwrap(), None);
        });
    }

    #[test]
    fn concurrent_consumers_receive_each_item_exactly_once() {
        let queue = BoundedQueue::new(3);
        thread::scope(|scope| {
            // from_fn 把无参数闭包当成 next。每次 pop 交出 Option，collect 读到 None 停止。
            // consume 只捕获共享引用，可以复制给两条线程。每次调用都新建自己的向量。
            let consume = || std::iter::from_fn(|| queue.pop()).collect::<Vec<_>>();
            let a = scope.spawn(consume);
            let b = scope.spawn(consume);
            // 借用队列，按值捕获每个写入者自己的范围起点。
            let q = &queue;
            thread::scope(|writers| {
                for start in [0, 100] {
                    writers.spawn(move || {
                        for value in start..start + 100 {
                            q.push(value).unwrap();
                        }
                    });
                }
            });
            queue.close();
            let mut all = a.join().unwrap();
            // extend 接管第二个向量的元素。不要求两个消费者各拿几项，排序后验证无遗漏、无重复。
            all.extend(b.join().unwrap());
            all.sort_unstable();
            assert_eq!(all, (0..200).collect::<Vec<_>>());
        });
    }

    #[test]
    // 预期测试函数发生 panic，并检查消息里含有指定文字，避免把无关故障当作通过。
    #[should_panic(expected = "队列容量必须为正")]
    fn zero_capacity_is_rejected() {
        let _ = BoundedQueue::<u8>::new(0);
    }
}
