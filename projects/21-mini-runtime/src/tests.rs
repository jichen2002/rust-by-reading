//! 通道控制交错顺序。只有测试用 Future 故意阻塞 poll，以便精确触发运行中唤醒。

use super::*;
use std::future::poll_fn;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

const TIMEOUT: Duration = Duration::from_secs(10);

#[test]
fn local_first_then_steal_from_the_other_end() {
    let mut state = State {
        queues: vec![VecDeque::from([1, 2]), VecDeque::from([3])],
        tasks: HashMap::new(),
        closing: false,
    };
    // 1 号先处理自己的 3，再从 0 号的尾部拿到 2。
    assert_eq!(state.next_id(1), Some(3));
    assert_eq!(state.next_id(1), Some(2));
    assert_eq!(state.next_id(0), Some(1));
    assert_eq!(state.next_id(0), None);
}

#[test]
fn concurrent_wakes_during_poll_schedule_one_more_turn_without_reentry() {
    let mut runtime = Runtime::new(2).unwrap();
    // 第一条通道把工作线程 ID 和 Waker 交给测试，第二条用 () 放行工作线程。
    // 超时只防止出错时永久卡住，先后顺序靠发送与接收建立。
    let (entered, first) = mpsc::channel();
    let (release, gate) = mpsc::channel();
    let calls = Arc::new(AtomicUsize::new(0));
    let count = Arc::clone(&calls);
    // poll_fn 把闭包变成 Future，每轮轮询把当前 &mut Context 交给它。
    // fetch_add 返回相加前的值，所以第一轮是 0。Relaxed 只用于计数，交错顺序由通道控制。
    let result = runtime.spawn(poll_fn(move |cx| {
        let round = count.fetch_add(1, Ordering::Relaxed);
        if round == 0 {
            entered
                .send((thread::current().id(), cx.waker().clone()))
                .unwrap();
            let _ = gate.recv_timeout(TIMEOUT);
            Poll::Pending
        } else {
            Poll::Ready(round)
        }
    }));
    let (busy, waker) = first.recv_timeout(TIMEOUT).unwrap();
    for _ in 0..32 {
        waker.wake_by_ref();
    }
    // 第一条线程还没交回 Future，此时另一条仍可以执行不相干的任务。
    let other = runtime.spawn(async { thread::current().id() });
    assert_ne!(other.recv_timeout(TIMEOUT).unwrap(), busy);
    assert_eq!(calls.load(Ordering::Relaxed), 1);
    release.send(()).unwrap();
    assert_eq!(result.recv_timeout(TIMEOUT).unwrap(), 1);
    waker.wake();
    drop(runtime);
    assert_eq!(calls.load(Ordering::Relaxed), 2);
}

#[test]
fn an_idle_future_can_be_woken_by_an_external_thread() {
    let mut runtime = Runtime::new(1).unwrap();
    let (send, recv) = mpsc::channel();
    let mut first = true;
    let result = runtime.spawn(poll_fn(move |cx| {
        if first {
            first = false;
            send.send(cx.waker().clone()).unwrap();
            Poll::Pending
        } else {
            Poll::Ready(42)
        }
    }));
    let ticket = recv.recv_timeout(TIMEOUT).unwrap();
    // 仅有一条工作线程。它开始下一个任务时，前一次 Pending 已经写回任务表。
    runtime.spawn(async {}).recv_timeout(TIMEOUT).unwrap();
    // try_recv 不等待。Empty 表示尚无结果但发送端还在，与关闭测试中的 Disconnected 不同。
    assert!(matches!(result.try_recv(), Err(mpsc::TryRecvError::Empty)));
    ticket.wake();
    assert_eq!(result.recv_timeout(TIMEOUT).unwrap(), 42);
}

#[test]
fn shutdown_cancels_idle_tasks_and_makes_stale_wakers_harmless() {
    let mut runtime = Runtime::new(1).unwrap();
    let (send, recv) = mpsc::channel();
    let pending = runtime.spawn(poll_fn(move |cx| {
        send.send(cx.waker().clone()).unwrap();
        // 没有 Ready(value) 可供推断，显式把这个 Future 的最终输出类型定为 ()。
        Poll::<()>::Pending
    }));
    let waker = recv.recv_timeout(TIMEOUT).unwrap();
    runtime.spawn(async {}).recv_timeout(TIMEOUT).unwrap();
    drop(runtime);
    assert_eq!(pending.try_recv(), Err(mpsc::TryRecvError::Disconnected));
    waker.wake();
}

#[test]
fn a_panicking_task_does_not_retire_the_worker() {
    let mut runtime = Runtime::new(1).unwrap();
    let failed = runtime.spawn(async { panic!("模拟轮询失败") });
    assert!(matches!(
        failed.recv_timeout(TIMEOUT),
        Err(mpsc::RecvTimeoutError::Disconnected)
    ));
    let result = runtime.spawn(async {
        YieldOnce::default().await;
        7
    });
    assert_eq!(result.recv_timeout(TIMEOUT).unwrap(), 7);
}

#[test]
fn many_yields_preserve_all_task_results() {
    let mut runtime = Runtime::new(4).unwrap();
    let tasks = (0..64)
        .map(|number| {
            runtime.spawn(async move {
                for _ in 0..32 {
                    YieldOnce::default().await;
                }
                number
            })
        })
        .collect::<Vec<_>>();
    for (expected, task) in tasks.into_iter().enumerate() {
        assert_eq!(task.recv_timeout(TIMEOUT).unwrap(), expected);
    }
    assert!(Runtime::new(0).is_err());
}
