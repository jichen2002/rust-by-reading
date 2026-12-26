//! 每次轮询前切换当前追踪上下文，在本次 poll 返回时恢复。
//! 从 Instrument::instrument 读到 Instrumented::poll，再看宏怎样生成调用。

// 让宏生成的 ::mini_tracing 路径也能在主库自己的测试里使用。
extern crate self as mini_tracing;

use std::{
    cell::RefCell,
    future::Future,
    pin::Pin,
    sync::Arc,
    task::{Context, Poll},
};

/// 用同名子跨度包裹安全的异步函数。父跨度在第一次轮询时读取。
///
/// ```compile_fail
/// #[mini_tracing::instrument]
/// fn synchronous() {}
/// ```
pub use mini_tracing_macros::instrument;
/// 在编译时校验名字，返回去掉两端空白并转为 ASCII 小写的字面量。
///
/// ```compile_fail
/// let _ = mini_tracing::span_name!("bad/name");
/// ```
pub use mini_tracing_macros::span_name;

thread_local! {
    // 每个线程都有自己的槽位，只描述“此刻正在执行谁”。暂停中的值由 Future 持有。
    // const 块让编译器求出初值。运行时仍可借助 RefCell 改写当前线程的槽位。
    static CURRENT: RefCell<Option<Span>> = const { RefCell::new(None) };
}

/// 一条从根到当前位置的路径。克隆 Arc 共享不可变文本。
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Span(Arc<str>);

impl Span {
    /// 从给定名字开始一条新路径，不继承当前上下文。
    pub fn root(name: &str) -> Self {
        Self(Arc::from(name))
    }

    /// 基于当前路径创建子跨度。没有父跨度时，新名字单独成为根。
    pub fn child(name: &str) -> Self {
        match Self::current() {
            Some(parent) => Self::root(&format!("{}/{name}", parent.path())),
            None => Self::root(name),
        }
    }

    /// 取得独立句柄，允许当前 poll 结束后将其显式传给另一个任务。
    pub fn current() -> Option<Self> {
        // with 只在闭包中提供 &RefCell<Option<Span>>。借用期间克隆 Option<Span>，
        // Some 分支只克隆 Arc 句柄，返回值无需继续借着槽位。
        CURRENT.with(|slot| slot.borrow().clone())
    }

    /// 返回的切片借用当前 Span，不借用线程局部槽位。
    pub fn path(&self) -> &str {
        // .0 取元组结构体的第一个字段。&Arc<str> 在返回位置可解引用强制转换为 &str。
        &self.0
    }

    fn enter(&self) -> Restore {
        // replace 交回旧值，不把 RefMut 守卫带进内层 poll。
        Restore(CURRENT.with(|slot| slot.replace(Some(self.clone()))))
    }
}

/// 在本次同步调用结束时恢复上一层。外层可能也在追踪，因此不能简单地清空。
struct Restore(Option<Span>);

impl Drop for Restore {
    fn drop(&mut self) {
        // Drop 只能取得 &mut self。take 把旧值移出并在原位留下 None。
        CURRENT.with(|slot| slot.replace(self.0.take()));
    }
}

/// 扩展 trait，为所有大小已知的 Future 提供 .instrument(span)。
pub trait Instrument: Future + Sized {
    fn instrument(self, span: Span) -> Instrumented<Self> {
        Instrumented {
            inner: Box::pin(self),
            span,
        }
    }
}

// 空实现复用 trait 中的方法体，这种对一类类型统一实现的写法称为 blanket impl。
impl<F: Future> Instrument for F {}

/// 包装器持有跨暂停点的身份和固定在堆上的内部 Future。
pub struct Instrumented<F> {
    inner: Pin<Box<F>>,
    span: Span,
}

impl<F: Future> Future for Instrumented<F> {
    type Output = F::Output;

    fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
        // 外层只包含可移动的句柄，get_mut 不需要 F: Unpin。
        let this = self.get_mut();
        // _restore 是具名变量，守卫要留到本次 poll 退出。写成 let _ 会在这一行末尾就恢复。
        let _restore = this.span.enter();
        // 直接转发调用者的 Waker。无论 Ready、Pending 或 panic 展开都会先恢复旧值。
        this.inner.as_mut().poll(cx)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::task::Waker;

    #[test]
    fn span_follows_the_future_between_threads() {
        // poll_fn 把可重复调用的闭包变成 Future。让同一个任务恰好跨过一次 Pending。
        let mut first = true;
        let mut task = std::future::poll_fn(move |cx| {
            assert_eq!(Span::current().unwrap().path(), "request");
            if first {
                first = false;
                cx.waker().wake_by_ref();
                Poll::Pending
            } else {
                Poll::Ready(())
            }
        })
        .instrument(Span::root("request"));

        // 测试亲自安排两轮 poll，noop 只提供接口要求的 Waker，不负责另行调度。
        let _a = Span::root("worker-a").enter();
        let mut cx = Context::from_waker(Waker::noop());
        assert!(Pin::new(&mut task).poll(&mut cx).is_pending());
        assert_eq!(Span::current().unwrap().path(), "worker-a");

        // move 只带走 task。线程 A 的守卫和 Context 留在原处，线程 B 各自创建一份。
        std::thread::spawn(move || {
            assert!(Span::current().is_none());
            let _b = Span::root("worker-b").enter();
            let mut cx = Context::from_waker(Waker::noop());
            assert!(Pin::new(&mut task).poll(&mut cx).is_ready());
            assert_eq!(Span::current().unwrap().path(), "worker-b");
        })
        .join()
        .unwrap();
        assert_eq!(Span::current().unwrap().path(), "worker-a");
    }

    #[test]
    fn pending_then_cancel_and_panic_restore_the_caller() {
        let _parent = Span::root("caller").enter();
        let mut future = Box::pin(
            async {
                assert_eq!(Span::current().unwrap().path(), "wait");
                // pending 的输出类型设为 ()，但不会真正就绪，供测试在挂起后主动 drop。
                std::future::pending::<()>().await;
            }
            .instrument(Span::root("wait")),
        );
        let mut cx = Context::from_waker(Waker::noop());
        assert!(future.as_mut().poll(&mut cx).is_pending());
        assert_eq!(Span::current().unwrap().path(), "caller");
        drop(future);
        assert_eq!(Span::current().unwrap().path(), "caller");

        // 捕获展开式 panic，随后才能在同一线程确认 Drop 已经把槽位恢复为 caller。
        let result = std::panic::catch_unwind(|| {
            let mut panics = async {
                panic!("模拟当前轮询中发生异常");
            }
            .instrument(Span::root("panic"));
            let mut cx = Context::from_waker(Waker::noop());
            let _ = Pin::new(&mut panics).poll(&mut cx);
        });
        assert!(result.is_err());
        assert_eq!(Span::current().unwrap().path(), "caller");
    }

    #[tokio::test]
    async fn names_and_early_return_keep_their_types() {
        const LABEL: &str = span_name!("  HTTP_In-2  ");
        assert_eq!(LABEL, "http_in-2");
        #[instrument]
        async fn parse(input: &str) -> Result<usize, std::num::ParseIntError> {
            let number = input.parse::<usize>()?;
            assert_eq!(Span::current().unwrap().path(), "parse");
            Ok(number)
        }
        assert!(parse("bad").await.is_err());
        assert_eq!(parse("42").await.unwrap(), 42);
        assert!(Span::current().is_none());
    }
}
