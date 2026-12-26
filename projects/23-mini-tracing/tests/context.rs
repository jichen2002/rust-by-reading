//! 用屏障强制两个独立任务在同一条线程上交错，避免用 sleep 猜执行顺序。
use mini_tracing::{Instrument, Span, instrument};
use std::sync::Arc;
use tokio::sync::{Barrier, oneshot};

fn current() -> String {
    Span::current().unwrap().path().to_owned()
}

#[instrument]
async fn serve(barrier: Arc<Barrier>, name: &'static str) {
    let expected = format!("{name}/serve");
    assert_eq!(current(), expected);
    // Tokio 的异步屏障让先到的任务挂起，同一线程仍可轮询另一个任务，直到两者会合。
    barrier.wait().await;
    assert_eq!(current(), expected);
    let inherited = Span::current().unwrap();
    // 独立提交的任务没有自动继承。对照显式绑定后的任务。
    let plain = tokio::spawn(async { Span::current() });
    let wrapped = tokio::spawn(async { current() }.instrument(inherited));
    assert!(plain.await.unwrap().is_none());
    assert_eq!(wrapped.await.unwrap(), expected);
    assert_eq!(current(), expected);
}

#[tokio::test(flavor = "current_thread")]
async fn interleaved_tasks_have_separate_paths() {
    let barrier = Arc::new(Barrier::new(2));
    let a = tokio::spawn(serve(barrier.clone(), "alpha").instrument(Span::root("alpha")));
    let b = tokio::spawn(serve(barrier, "beta").instrument(Span::root("beta")));
    // a 和 b 都是已经提交的任务句柄。try_join! 在这里等待两个 Result<(), JoinError>。
    // 任一任务在抵达屏障前失败时就能报告错误，无须等另一方通过屏障。
    // 仅丢弃另一个 JoinHandle 不会取消其任务，下一项测试单独验证这一点。
    tokio::try_join!(a, b).unwrap();
    assert!(Span::current().is_none());
}

#[tokio::test]
async fn try_join_error_leaves_the_other_task_running() {
    // 第一个任务无法自行完成，主动请求取消，确保它的句柄返回 JoinError。
    let cancelled = tokio::spawn(std::future::pending::<()>());
    cancelled.abort();

    // oneshot 的一对端点只能传递一次值。第一条通道控制放行，第二条带回完成信号。
    // 由下面的两次 send 推断，第一条通道传 ()，第二条传 &'static str。
    // 接收端可直接 .await，发送端 send 按值取走自身，无须 .await。
    let (release, gate) = oneshot::channel();
    let (finished, done) = oneshot::channel();
    let other = tokio::spawn(async move {
        gate.await.unwrap();
        finished.send("完成").unwrap();
    });

    let error = tokio::try_join!(cancelled, other).unwrap_err();
    assert!(error.is_cancelled());
    // 直到 try_join! 提前返回才放行。另一个句柄已经被丢弃，但任务仍能收到信号并回复。
    release.send(()).unwrap();
    assert_eq!(done.await.unwrap(), "完成");
}

#[instrument]
async fn sample() -> String {
    tokio::task::yield_now().await;
    current()
}

/// 与 GUIDE 中的简化展开对应。内外两个函数必须读取同一条路径。
async fn expanded() -> String {
    ::mini_tracing::Instrument::instrument(
        async move {
            tokio::task::yield_now().await;
            current()
        },
        ::mini_tracing::Span::child(stringify!(sample)),
    )
    .await
}

#[tokio::test]
async fn expanded_form_uses_parent_at_first_poll() {
    let original = sample(); // 此处没有父跨度。
    let explicit = expanded();
    let parent = Span::root("request");
    let first = original.instrument(parent.clone()).await;
    let second = explicit.instrument(parent).await;
    assert_eq!(first, "request/sample");
    assert_eq!(first, second);
    assert!(Span::current().is_none());
}
