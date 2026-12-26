//! 一个内存价目表。每个请求指定商品、数量和模拟处理耗时，便于复现超时路径。

use std::{num::NonZeroU16, sync::Arc, time::Duration};

use tokio::task::JoinSet;

use crate::service::{Deadline, Limit, MapResponse, Service, Timed};

/// 请求按值移动到任务中，不保留输入文件里的切片。
struct Request {
    product: String,
    count: NonZeroU16,
    delay: Duration,
}

impl Request {
    /// 每行恰好三个空白分隔的字段。零数量、超出范围的数字或多余字段都拒绝。
    fn parse(line: &str) -> Result<Self, &'static str> {
        let mut words = line.split_whitespace();
        let (Some(product), Some(count), Some(delay), None) =
            (words.next(), words.next(), words.next(), words.next())
        else {
            return Err("需要商品、数量和处理毫秒数");
        };
        // 下方 Self { count, … } 把 parse 的目标定为 NonZeroU16，
        // 所以零和超出 u16 的值都会走 map_err。省略类型实参仍然有范围检查。
        let count = count.parse().map_err(|_| "数量必须是 1 至 65535 的整数")?;
        let delay = delay.parse::<u32>().map_err(|_| "处理毫秒数必须是 u32")?;
        Ok(Self {
            // 同样是 into，product 由 &str 复制成 String，delay 则由 u32 无损扩成 u64。
            product: product.into(),
            count,
            delay: Duration::from_millis(delay.into()),
        })
    }
}

struct Catalog;
struct Missing;
struct Quote {
    units: u16,
    total_cents: u32,
}

/// 只负责查价与计算。超时、并发限制、展示格式都留给其他层。
impl Service<Request> for Catalog {
    type Response = Quote;
    type Error = Missing;

    async fn call(&self, request: Request) -> Result<Quote, Missing> {
        // 计时器让任务暂时交还执行权，其他请求仍然可以推进。
        tokio::time::sleep(request.delay).await;
        let cents = match request.product.as_str() {
            "apple" => 300,
            "pear" => 450,
            _ => return Err(Missing),
        };
        // get 取出普通 u16。乘法前先扩为 u32，避免在 u16 上计算总价时溢出。
        let units = request.count.get();
        Ok(Quote {
            units,
            total_cents: u32::from(units) * cents,
        })
    }
}

/// 返回一个具体但不在签名中写全的服务类型。成功值和错误类型是调用方可见的约定。
fn quotes() -> impl Service<Request, Response = String, Error = Timed<Missing>> {
    let timed = Deadline {
        inner: Catalog,
        budget: Duration::from_millis(300),
    };
    // Limit::new 的第二个参数把 try_into 的目标定为 NonZeroUsize。
    // 这里无后缀的 2 推断为 usize，转成 NonZeroUsize 时只需检查非零。
    // 若已经有 u16 变量，可先 usize::from(n) 再 try_into()，转换不会自动串联。
    let limited = Limit::new(timed, 2.try_into().unwrap());
    MapResponse {
        inner: limited,
        map: |quote: Quote| format!("OK {} 件 {} 分", quote.units, quote.total_cents),
    }
}

/// 每个请求独立执行。业务失败保留为一行，格式错误和任务异常才让整批返回 Err。
pub async fn quote_batch(input: &str) -> Result<String, String> {
    // collect 碰到第一个 Err 就停止。解析阶段不会提前发出任何请求。
    let requests: Vec<_> = input
        .lines()
        .enumerate()
        .map(|(i, line)| Request::parse(line).map_err(|e| format!("第 {} 行，{e}", i + 1)))
        .collect::<Result<_, _>>()?;
    let service = Arc::new(quotes());
    let mut tasks = JoinSet::new();
    // 为每个输入位置保留一格。预先给定长度才能用下标赋值，仅预留容量还不够。
    let mut rows = vec![String::new(); requests.len()];
    for (index, request) in requests.into_iter().enumerate() {
        // 每个任务克隆同一份服务的句柄，所有请求才能共享同一个 Limit。
        let service = Arc::clone(&service);
        tasks.spawn(async move {
            // call 会取走 request，提前保留商品名用于成功和失败两种输出。
            let product = request.product.clone();
            let status = match service.call(request).await {
                Ok(summary) => summary,
                Err(Timed::Inner(Missing)) => "MISSING".into(),
                Err(Timed::Timeout) => "TIMEOUT".into(),
            };
            (index, format!("{product}\t{status}\n"))
        });
    }
    // 集合为空才得到 None。Some 中的 Result 描述任务能否交回 (usize, String)。
    // TIMEOUT 仍能交回一行。任务被取消或 panic 时，下面的 ? 会让整批返回 Err。
    while let Some(result) = tasks.join_next().await {
        let (index, row) = result.map_err(|e| e.to_string())?;
        rows[index] = row;
    }
    Ok(rows.concat())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test(start_paused = true)]
    async fn reports_success_missing_and_timeout_in_input_order() {
        let out = quote_batch("pear 2 200\norange 1 0\napple 1 999\napple 3 1")
            .await
            .unwrap();
        assert_eq!(
            out,
            "pear\tOK 2 件 900 分\norange\tMISSING\napple\tTIMEOUT\napple\tOK 3 件 900 分\n"
        );
        assert_eq!(quote_batch("").await.unwrap(), "");
    }

    #[tokio::test]
    async fn join_errors_distinguish_cancellation_and_panic() {
        // 固定成与报价任务相同的输出类型。每次只放一个任务，不依赖调度次序。
        let mut tasks = JoinSet::<(usize, String)>::new();
        // 标准库的 pending 构造一个永远不返回 Ready 的 Future，避免正常完成抢在取消前。
        // spawn 返回 AbortHandle。abort 只请求取消，等 join_next 回收时才能确认结果。
        let handle = tasks.spawn(std::future::pending());
        handle.abort();
        // unwrap 取出 Some，unwrap_err 再取出 Err 中的 JoinError。
        let cancelled = tasks.join_next().await.unwrap().unwrap_err();
        assert!(cancelled.is_cancelled());

        tasks.spawn(async { panic!("模拟报价任务异常") });
        let panicked = tasks.join_next().await.unwrap().unwrap_err();
        assert!(panicked.is_panic());
        assert!(tasks.join_next().await.is_none());
    }

    #[test]
    fn rejects_wrong_count_delay_and_shape() {
        for line in [
            "",
            "apple 0 1",
            "apple 65536 1",
            "apple 1 -1",
            "apple 1 0 other",
        ] {
            assert!(Request::parse(line).is_err(), "{line}");
        }
    }

    // 第二种接法只用于对照。把不同的服务放进同一个列表，并允许 Future 借用服务。
    type Reply<'a> =
        std::pin::Pin<Box<dyn Future<Output = Result<String, Timed<Missing>>> + Send + 'a>>;

    trait DynQuotes: Sync {
        // '_ 根据 &self 推导，调用者必须在借用结束前用完这个 Future。
        fn quote(&self, request: Request) -> Reply<'_>;
    }

    // 满足相同输入、输出与错误约束的 S 都能使用这层转换，无须改动原来的中间件。
    impl<S> DynQuotes for S
    where
        S: Service<Request, Response = String, Error = Timed<Missing>>,
    {
        fn quote(&self, request: Request) -> Reply<'_> {
            // 每个 S 的 call 返回的 Future 都可能不同。在这里把它们装入同一种指针。
            Box::pin(self.call(request))
        }
    }

    #[tokio::test(start_paused = true)]
    async fn two_service_types_can_share_one_list() {
        let regular = quotes();
        // 另一条路径只设置期限，返回总金额。它和 regular 的具体类型不同。
        let compact = MapResponse {
            inner: Deadline {
                inner: Catalog,
                budget: Duration::from_millis(300),
            },
            map: |quote: Quote| format!("{} 分", quote.total_cents),
        };
        // 两种服务的具体类型不同，数组统一保存 trait 对象引用。
        // zip 每次配对一项服务和一条预期文字，较短的一侧用完就结束。
        let services: [&dyn DynQuotes; 2] = [&regular, &compact];
        for (service, expected) in services.into_iter().zip(["OK 2 件 600 分", "600 分"]) {
            let reply = service.quote(Request::parse("apple 2 20").unwrap()).await;
            // ok 把 Err 丢成 None。as_deref 再从 Option<String> 借出 Option<&str> 供比较。
            // 下一次调用要核对错误种类，就不能用 ok 丢掉错误了。
            assert_eq!(reply.ok().as_deref(), Some(expected));
            let late = service.quote(Request::parse("apple 2 900").unwrap()).await;
            assert!(matches!(late, Err(Timed::Timeout)));
        }
    }
}
