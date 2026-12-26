//! 用屏障强制两个独立任务在同一条线程上交错，避免用 sleep 猜执行顺序。
use mini_tracing::{Instrument, Span, instrument};
use std::sync::Arc;
use tokio::sync::Barrier;

fn current() -> String {
    Span::current().unwrap().path().to_owned()
}

#[instrument]
async fn serve(barrier: Arc<Barrier>, name: &'static str) {
    let expected = format!("{name}/serve");
    assert_eq!(current(), expected);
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
    // 任一任务在抵达屏障前失败时立即报错，避免另一个任务永远等不到同伴。
    tokio::try_join!(a, b).unwrap();
    assert!(Span::current().is_none());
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
