//! 每层中间件都实现相同的异步接口。它只依赖内层的服务契约，不了解具体报价规则。

use std::time::Duration;
use tokio::sync::Semaphore;

/// 请求类型是 trait 的输入参数。一次实现选定自己的成功值和错误类型。
/// 这个 trait 只在程序内部使用，调用方以具体类型或泛型静态分发。
pub(crate) trait Service<Request>: Sync {
    type Response;
    type Error;

    // Rust 2024 的 prelude 已经引入标准库的 Future，因此文件顶部无须再写 use。
    // 在 trait 方法返回位置明确要求 Future 可跨线程移动，JoinSet::spawn 需要这个保证。
    // 具体实现仍可写 async fn，编译器会检查它生成的 Future 是否满足约束。
    fn call(
        &self,
        request: Request,
    ) -> impl Future<Output = Result<Self::Response, Self::Error>> + Send;
}

/// 把内层成功响应交给一个同步转换函数。错误直接透传。
pub(crate) struct MapResponse<S, F> {
    pub inner: S,
    pub map: F,
}

impl<R, S, F, Out> Service<R> for MapResponse<S, F>
where
    R: Send,
    S: Service<R>,
    // 使用关联类型约束闭包的输入，Out 由这个可调用值的返回类型确定。
    F: Fn(S::Response) -> Out + Sync,
{
    type Response = Out;
    type Error = S::Error;

    async fn call(&self, request: R) -> Result<Out, S::Error> {
        // await 后才是 Result。借用转换器，下一次请求还会用到同一个 F。
        self.inner.call(request).await.map(&self.map)
    }
}

/// 包装内层业务错误，让超时有自己的枚举变体。
#[derive(Debug, PartialEq)]
pub(crate) enum Timed<E> {
    Inner(E),
    Timeout,
}

/// 给每次内部调用独立的等待预算。计时从进入此层开始。
pub(crate) struct Deadline<S> {
    pub inner: S,
    pub budget: Duration,
}

impl<R: Send, S: Service<R>> Service<R> for Deadline<S> {
    type Response = S::Response;
    type Error = Timed<S::Error>;

    async fn call(&self, request: R) -> Result<Self::Response, Self::Error> {
        // 外层 Result 由计时器产生，内层 Result 由服务产生。
        let result = tokio::time::timeout(self.budget, self.inner.call(request)).await;
        match result {
            // Timed::Inner 是可调用的变体构造器，map_err 只在内层失败时用它包装错误。
            Ok(reply) => reply.map_err(Timed::Inner),
            Err(_) => Err(Timed::Timeout),
        }
    }
}

/// 所有调用共享这一层的信号量。限制进入内部服务的请求数量，等待者仍然存在。
pub(crate) struct Limit<S> {
    inner: S,
    slots: Semaphore,
}

impl<S> Limit<S> {
    /// 这里用固定的正数创建服务，避免零许可让请求永久排队。
    pub fn new(inner: S, capacity: std::num::NonZeroUsize) -> Self {
        Self {
            inner,
            slots: Semaphore::new(capacity.get()),
        }
    }
}

impl<R: Send, S: Service<R>> Service<R> for Limit<S> {
    type Response = S::Response;
    type Error = S::Error;

    async fn call(&self, request: R) -> Result<Self::Response, Self::Error> {
        // 只有此层持有信号量，没有关闭入口。具名守卫必须跨过下一处 await。
        // 若写成 let _ = ...，许可会在当前语句结束时立即归还。
        // acquire 返回的 Future 就绪时，成功值是借用信号量的 SemaphorePermit。
        let _permit = self.slots.acquire().await.expect("内部信号量始终开放");
        self.inner.call(request).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // 只等指定时长就成功。用可控的服务单独验证中间件，不依赖商品价格。
    struct Delay;

    impl Service<u64> for Delay {
        type Response = u64;
        type Error = ();

        async fn call(&self, ms: u64) -> Result<u64, ()> {
            tokio::time::sleep(Duration::from_millis(ms)).await;
            Ok(ms)
        }
    }

    // 测试宏创建暂停逻辑时钟的运行时。没有可运行的工作时，Tokio 能直接推进到下个计时点。
    #[tokio::test(start_paused = true)]
    async fn layer_order_decides_whether_waiting_counts() {
        let budget = Duration::from_millis(100);
        let capacity = std::num::NonZeroUsize::MIN;
        // 同时发起两个 70 ms 的调用，只有一个许可。先取得许可再开始计时。
        let inside = Limit::new(
            Deadline {
                inner: Delay,
                budget,
            },
            capacity,
        );
        // join! 让当前任务轮询两个 Future，等两者完成后按参数顺序返回结果。
        // 这里没有 spawn，因而也没有 quote_batch 回收独立任务时的 JoinError 这一层。
        let (a, b) = tokio::join!(inside.call(70), inside.call(70));
        assert_eq!((a, b), (Ok(70), Ok(70)));

        // 计时器移到外层。第二个获得许可的请求会在排队加执行共 100 ms 后超时。
        let outside = Deadline {
            inner: Limit::new(Delay, capacity),
            budget,
        };
        let (a, b) = tokio::join!(outside.call(70), outside.call(70));
        // | 在模式里连接两种合法结果。只要求一个成功、一个超时，不假定谁先领到许可。
        assert!(matches!(
            (a, b),
            (Ok(70), Err(Timed::Timeout)) | (Err(Timed::Timeout), Ok(70))
        ));
        // 超时丢弃尚未完成的内部 Future，许可随守卫归还。
        assert_eq!(outside.call(1).await, Ok(1));
    }
}
