//! 一个多线程 Future 执行器。先读 Runtime::spawn 和 worker，再读 Ticket 的唤醒路径。
//! 调度元数据统一加锁，用户 Future 的 poll 和析构都在锁外。队列只保存任务编号。

use std::collections::{HashMap, VecDeque};
use std::future::Future;
use std::io;
use std::marker::PhantomData;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::pin::Pin;
use std::rc::Rc;
use std::sync::{Arc, Condvar, Mutex, Weak, mpsc};
use std::task::{Context, Poll, Wake, Waker};
use std::thread::{self, JoinHandle};

// 外层异步块会通过专属通道送出具体结果，因此所有任务都能存成返回 () 的 Future。
// 在工作线程之间移动的是固定住目标的 Box 句柄，Future 本身的地址保持不变。
type Job = Pin<Box<dyn Future<Output = ()> + Send + 'static>>;

/// 状态与队列在同一把锁下变化。Running 和 Notified 表示 Future 已由某个工作线程取走。
enum Phase {
    Queued,
    Running,
    Notified,
    Idle,
}

struct Task {
    phase: Phase,
    future: Option<Job>,
    // 首次提交到 0 号队列，之后优先回到上次运行它的线程。
    home: usize,
}

struct State {
    queues: Vec<VecDeque<usize>>,
    tasks: HashMap<usize, Task>,
    closing: bool,
}

impl State {
    /// 先从自己的队首取。没有本地工作时，从其他队列的队尾窃取一项。
    fn next_id(&mut self, worker: usize) -> Option<usize> {
        if let Some(id) = self.queues[worker].pop_front() {
            return Some(id);
        }
        for step in 1..self.queues.len() {
            // % 取余让编号越过末尾后回到 0。step 不取队列总数，避免再查自己的队列。
            let other = (worker + step) % self.queues.len();
            if let Some(id) = self.queues[other].pop_back() {
                return Some(id);
            }
        }
        None
    }
}

struct Shared {
    state: Mutex<State>,
    ready: Condvar,
}

/// 唤醒句柄只需任务编号和调度器的弱引用。Future 可以保存自己的 Waker 而不会构成强引用环。
struct Ticket {
    id: usize,
    shared: Weak<Shared>,
}

impl Wake for Ticket {
    fn wake(self: Arc<Self>) {
        self.wake_by_ref();
    }

    fn wake_by_ref(self: &Arc<Self>) {
        // Weak::upgrade 在仍有强引用时返回 Some(Arc<Shared>)，否则通知已经无处可送。
        let Some(shared) = self.shared.upgrade() else {
            return;
        };
        let mut state = shared.state.lock().unwrap();
        let Some(task) = state.tasks.get_mut(&self.id) else {
            // 完成或关闭后，遗留在外部的 Waker 已失效。任务编号不会复用。
            return;
        };
        match task.phase {
            Phase::Idle => {
                // 已挂起且没有任何线程在 poll，可以重新入队。
                task.phase = Phase::Queued;
                let home = task.home;
                state.queues[home].push_back(self.id);
                shared.ready.notify_one();
            }
            // poll 尚未结束。先记下唤醒，让持有 Future 的线程负责后续入队。
            Phase::Running => task.phase = Phase::Notified,
            // 已有一次待执行的 poll，合并重复通知。
            Phase::Queued | Phase::Notified => {}
        }
    }
}

/// 执行器的所有者。固定数量的线程处理任务，所有者离开作用域时取消未完成工作并回收线程。
pub struct Runtime {
    shared: Arc<Shared>,
    workers: Vec<JoinHandle<()>>,
    next_id: usize,
    // 只允许创建者持有执行器，禁止把它送进自己的任务再尝试 join 当前线程。
    owner: PhantomData<Rc<()>>,
}

impl Runtime {
    /// 创建 1 至 64 条线程。部分线程创建失败时，已创建的线程也会由 Drop 回收。
    pub fn new(size: usize) -> io::Result<Self> {
        if !(1..=64).contains(&size) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "工作线程数应在 1 到 64 之间",
            ));
        }
        let shared = Arc::new(Shared {
            state: Mutex::new(State {
                // vec![值; 数量] 用 Clone 构造重复元素。这里各自拥有空队列，互不共享。
                queues: vec![VecDeque::new(); size],
                tasks: HashMap::new(),
                closing: false,
            }),
            ready: Condvar::new(),
        });
        let mut runtime = Self {
            shared,
            workers: Vec::new(),
            next_id: 0,
            owner: PhantomData,
        };
        for index in 0..size {
            let shared = Arc::clone(&runtime.shared);
            // Builder::spawn 将线程创建失败表示为 io::Error。成功才把 JoinHandle<()> 存入
            // workers。中途遇到 ? 提前返回时，已构造的 runtime 仍会走 Drop。
            runtime
                .workers
                .push(thread::Builder::new().spawn(move || worker(index, shared))?);
        }
        Ok(runtime)
    }

    /// 提交 Future，返回专属结果接收端。丢弃接收端不会取消任务。
    /// 任务 panic 或被取消且未送出结果时，接收端会断开。任务编号耗尽时 panic。
    pub fn spawn<F>(&mut self, future: F) -> mpsc::Receiver<F::Output>
    where
        F: Future + Send + 'static,
        F::Output: Send + 'static,
    {
        let id = self.next_id;
        self.next_id = id.checked_add(1).expect("任务编号耗尽");
        let (sender, receiver) = mpsc::channel();
        // async move 取得 future 和 sender 的所有权，直到工作线程 poll 才执行。
        let job: Job = Box::pin(async move {
            let output = future.await;
            let _ = sender.send(output);
        });
        let mut state = self.shared.state.lock().unwrap();
        state.tasks.insert(
            id,
            Task {
                phase: Phase::Queued,
                future: Some(job),
                home: 0,
            },
        );
        state.queues[0].push_back(id);
        self.shared.ready.notify_one();
        receiver
    }
}

/// 拿走唯一的 Future。检查所有队列与进入等待共用一把锁，避免在中间错过通知。
fn claim(shared: &Shared, index: usize) -> Option<(usize, Job)> {
    let mut state = shared.state.lock().unwrap();
    while !state.closing {
        if let Some(id) = state.next_id(index) {
            let task = state.tasks.get_mut(&id).expect("队列里的任务仍在表中");
            task.phase = Phase::Running;
            task.home = index;
            return Some((id, task.future.take().expect("就绪任务持有 Future")));
        }
        // wait 接管 MutexGuard，等待时释放锁，返回时重新持锁。唤醒后要重查关闭标志和队列。
        state = shared.ready.wait(state).unwrap();
    }
    None
}

/// 每次只 poll 一次。锁外运行允许 Future 同步调用自己的 Waker，也允许其他线程同时执行。
fn worker(index: usize, shared: Arc<Shared>) {
    while let Some((id, mut future)) = claim(&shared, index) {
        let ticket = Arc::new(Ticket {
            id,
            shared: Arc::downgrade(&shared),
        });
        // ticket 已是 Arc<Ticket>。这里直接移交句柄，本轮不用另外保留一份。
        let waker = Waker::from(ticket);
        let mut cx = Context::from_waker(&waker);
        // 只在展开模式捕获本次 poll 的 panic。出错的 Future 会被丢弃，绝不再次轮询。
        let outcome = catch_unwind(AssertUnwindSafe(|| future.as_mut().poll(&mut cx)));

        let mut state = shared.state.lock().unwrap();
        if state.closing {
            // Drop 已取走任务表。先解锁，再由局部变量析构正在运行的 Future。
            drop(state);
            return;
        }
        // matches! 用模式检查嵌套的 Result 和 Poll，只有正常返回 Pending 才能重新保存任务。
        if matches!(outcome, Ok(Poll::Pending)) {
            let task = state.tasks.get_mut(&id).expect("任务尚未完成");
            task.future = Some(future);
            if matches!(task.phase, Phase::Notified) {
                // poll 返回前已经收到唤醒，补上这次运行机会。
                task.phase = Phase::Queued;
                state.queues[index].push_back(id);
                shared.ready.notify_one();
            } else {
                task.phase = Phase::Idle;
            }
        } else {
            // 完成或 panic 后立即移除。表里的 future 此时为 None，实际值仍在局部变量中。
            state.tasks.remove(&id);
        }
        drop(state);
    }
}

impl Drop for Runtime {
    fn drop(&mut self) {
        let remaining = {
            let mut state = self.shared.state.lock().unwrap();
            state.closing = true;
            // 原地换入空表。已排队和挂起的 Future 都转到锁外析构。
            std::mem::take(&mut state.tasks)
        };
        self.shared.ready.notify_all();
        drop(remaining);
        // drain(..) 借用向量并移出全部句柄，让 join 按值接收每个 JoinHandle。
        for worker in self.workers.drain(..) {
            // 已经在 poll 的任务要等本次调用返回，无法强制抢占阻塞的用户代码。
            let _ = worker.join();
        }
    }
}

/// 主动让出一次执行机会。首次 poll 先唤醒自身再返回 Pending，下一次返回 Ready。
#[derive(Default)]
pub struct YieldOnce(bool);

impl Future for YieldOnce {
    type Output = ();

    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<()> {
        if self.0 {
            Poll::Ready(())
        } else {
            self.0 = true;
            cx.waker().wake_by_ref();
            Poll::Pending
        }
    }
}

#[cfg(test)]
mod tests;
