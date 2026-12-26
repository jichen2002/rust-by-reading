//! 一条线程轮询任意多个任务。只取出收到通知的任务，不扫描仍在等待的 Future。
//! 先读 `YieldOnce::poll`，再读 `Ticket` 怎样把编号送回 `Executor::run`。

use std::{
    future::Future,
    pin::Pin,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    task::{Context, Poll, Wake, Waker},
};

/// 第一次轮询请求稍后再运行，第二次完成。此 Future 只让出一次执行权。
/// 派生的 Default 用字段的默认值构造实例，bool 从 false 开始。
#[derive(Default)]
pub struct YieldOnce {
    yielded: bool,
}

impl Future for YieldOnce {
    type Output = ();

    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<()> {
        if self.yielded {
            return Poll::Ready(());
        }
        // 结构体只含 bool，自动实现 Unpin，故可通过 Pin<&mut Self> 改字段。
        self.yielded = true;
        // 先安排再次轮询，再返回 Pending。调用 wake 不会递归进入 poll。
        cx.waker().wake_by_ref();
        Poll::Pending
    }
}

/// 每个任务有自己的唤醒地址。跨线程发送的只有编号，Future 始终留在执行器线程。
struct Ticket {
    id: usize,
    queued: AtomicBool,
    sender: mpsc::Sender<usize>,
}

impl Wake for Ticket {
    // wake 消耗一个 Arc，wake_by_ref 只借用，二者执行同一段入队逻辑。
    fn wake(self: Arc<Self>) {
        self.wake_by_ref();
    }

    fn wake_by_ref(self: &Arc<Self>) {
        // 原子交换返回旧值。只有把 false 改成 true 的一方负责投递，合并重复通知。
        if !self.queued.swap(true, Ordering::AcqRel) {
            // 队列关闭意味着执行器已退出，此时晚到的通知可以忽略。
            let _ = self.sender.send(self.id);
        }
    }
}

// 不同 async 块的匿名类型不同。dyn 擦除具体类型，Pin<Box<_>> 固定堆上那个值。
type Task<'a> = Pin<Box<dyn Future<Output = ()> + 'a>>;

/// 先登记一批任务，再在当前线程运行到全部完成。任务可借用活到运行结束的数据。
/// 这里同样派生 Default。Vec 的默认值是空向量，起初没有待运行的任务。
#[derive(Default)]
pub struct Executor<'a> {
    tasks: Vec<Task<'a>>,
}

impl<'a> Executor<'a> {
    /// 这里只保存 Future，直到 run 才会第一次轮询。无需 Send 或 'static。
    pub fn spawn(&mut self, task: impl Future<Output = ()> + 'a) {
        self.tasks.push(Box::pin(task));
    }

    /// 消耗执行器并阻塞当前线程。若有任务永久等待且无人唤醒，运行不会自行结束。
    pub fn run(self) {
        let (sender, ready) = mpsc::channel();
        // 从下面的 push 反推，槽位是 Option<(Task<'a>, Arc<Ticket>)>。
        // Some 保存任务和唤醒句柄，None 表示这个编号已经用完。
        let mut slots = Vec::new();
        for (id, task) in self.tasks.into_iter().enumerate() {
            let ticket = Arc::new(Ticket {
                id,
                sender: sender.clone(),
                queued: AtomicBool::new(false),
            });
            ticket.wake_by_ref(); // 首次轮询也需要一个就绪通知。
            slots.push(Some((task, ticket)));
        }

        let mut remaining = slots.len();
        while remaining != 0 {
            // recv 在队列空时休眠。只要仍有未完成任务，它的 Ticket 就持有发送端。
            let id = ready.recv().expect("未完成任务还持有发送端");
            // 匹配的是槽位的可变引用。模式沿着引用解构，两个名字都借用字段，
            // task 是 &mut Task<'a>，ticket 是 &mut Arc<Ticket>，没有移出元组。
            let Some((task, ticket)) = &mut slots[id] else {
                // 某次 poll 可能既发出唤醒又返回 Ready，已经完成的槽位不再轮询。
                continue;
            };
            // 必须在 poll 前清标记。若放在 poll 后，会丢失本轮内部的唤醒。
            ticket.queued.swap(false, Ordering::AcqRel);
            let waker = Waker::from(Arc::clone(ticket));
            let mut context = Context::from_waker(&waker);
            if task.as_mut().poll(&mut context).is_ready() {
                // ticket 用到克隆句柄为止，task 用到 poll 为止。两份借用都已结束。
                // 设为 None 立即释放 Future，保留下标，不让旧 Waker 指向别的任务。
                slots[id] = None;
                remaining -= 1;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{cell::Cell, future::poll_fn, thread};

    #[test]
    fn yield_requests_one_more_poll() {
        let mut yielding = YieldOnce::default();
        let (sender, ready) = mpsc::channel();
        let ticket = Arc::new(Ticket {
            id: 7,
            queued: AtomicBool::new(false),
            sender,
        });
        let waker = Waker::from(ticket);
        let mut cx = Context::from_waker(&waker);
        assert!(Pin::new(&mut yielding).poll(&mut cx).is_pending());
        // 第一轮 poll 已经发过一次唤醒，再发一次也应只有一个编号。
        // try_recv 立即检查队列，若用 recv 检查第二项，空队列会让测试一直等待。
        waker.wake_by_ref();
        assert_eq!(ready.try_recv().unwrap(), 7);
        assert!(ready.try_recv().is_err());
        assert!(Pin::new(&mut yielding).poll(&mut cx).is_ready());
    }

    #[test]
    fn stale_wake_never_repolls_a_completed_task() {
        // poll_fn 把闭包包装成 Future，每次轮询都把 Context 交给闭包。
        // Cell 让测试和闭包共用计数器。任务发了唤醒却又当场完成，旧通知必须被忽略。
        let count = Cell::new(0);
        let mut executor = Executor::default();
        executor.spawn(poll_fn(|cx| {
            count.set(count.get() + 1);
            cx.waker().wake_by_ref();
            Poll::Ready(())
        }));
        executor.spawn(YieldOnce::default());
        executor.run();
        assert_eq!(count.get(), 1);
    }

    #[test]
    fn another_thread_can_wake_a_local_future() {
        // Cell 没有跨线程共享，辅助线程只拿到可在线程间传递的 Waker。
        let seen = Cell::new(false);
        let mut executor = Executor::default();
        executor.spawn(poll_fn(|cx| {
            // replace 写入 true 并返回旧值。第一次创建通知线程，第二次才完成。
            if seen.replace(true) {
                return Poll::Ready(());
            }
            // cx.waker() 只给 &Waker。克隆出拥有的句柄，辅助线程才能在本轮 poll 后继续用它。
            let waker = cx.waker().clone();
            thread::spawn(move || waker.wake());
            Poll::Pending
        }));
        executor.run();
        assert!(seen.get());
    }
}
