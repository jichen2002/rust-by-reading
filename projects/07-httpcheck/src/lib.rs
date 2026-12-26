//! 按固定配置检查本机 HTTP 服务。
//!
//! 可以先从 `probe.rs` 的一次 GET 读起，再看本文件中 `drive` 如何补充任务，
//! 最后看 [`run`] 如何同时等候整批结果和外部停止信号。

mod config;
mod probe;

use std::io;

use reqwest::Client;
use tokio::task::{JoinError, JoinSet};

// pub use 在库根重新导出类型。调用者可写 httpcheck::Config，config 模块本身依旧私有。
pub use config::Config;
pub use probe::{Outcome, Report};

/// 把解析、客户端初始化、任务和 I/O 错误统一送到命令行入口。
/// 单个服务的失败是 [`Outcome`]，不会从这里提前退出。
pub type Error = Box<dyn std::error::Error + Send + Sync>;

/// 正常结束时按配置顺序交付所有记录。收到停止信号时舍弃这批结果。
#[derive(Debug)]
pub enum Batch {
    Finished(Vec<Report>),
    Cancelled,
}

/// 执行一批检查。`stop` 可以是 Ctrl+C，也可以是测试中自行构造的 Future。
///
/// 停止信号就绪时优先处理它，取消并等候尚未收回的任务。如果信号本身出错、
/// 客户端初始化失败或子任务异常退出，返回错误。请求失败则保留在结果中。
pub async fn run(
    config: Config,
    stop: impl Future<Output = io::Result<()>>,
) -> Result<Batch, Error> {
    // 这里用 reqwest 的构建器依次关闭代理、跳转和自动重试，最后 build 才尝试创建客户端。
    // builder 配置对所有请求都有效。限制访问范围时，还要避免代理和重定向改变目的地。
    let client = Client::builder()
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .retry(reqwest::retry::never())
        .timeout(config.timeout)
        .build()?;

    // 集合归 run 所有，drive 只借用它。这样即使 drive 没有运行到末尾，
    // 另一条分支胜出后，run 也可以收回集合里的任务。
    // drive 的参数把元素类型定为 (usize, Report)。select! 在当前任务中轮询两个分支，
    // 第一个匹配的分支给出整个表达式的值，另一个分支的 Future 随后被丢弃。
    let mut jobs = JoinSet::new();
    let result = tokio::select! {
        // 同一轮都就绪时，按书写顺序先检查 stop。
        biased;
        // 左侧是匹配完成值的模式。|()| 解构 Ok 内的单元值，map_err 把错误统一为 Error。
        signal = stop => signal.map(|()| Batch::Cancelled).map_err(Error::from),
        reports = drive(config, client, &mut jobs) => reports.map(Batch::Finished).map_err(Error::from),
    };
    // 这里刻意没有提前用 ? 返回。即使信号或某个任务出错，也先取消并收完其余任务。
    jobs.shutdown().await;
    result
}

/// 容量空出来时才提交新任务。等待次序取决于谁先完成，输出次序由原始下标恢复。
async fn drive(
    config: Config,
    client: Client,
    jobs: &mut JoinSet<(usize, Report)>,
) -> Result<Vec<Report>, JoinError> {
    let mut pending = config.services.into_iter().enumerate();
    let mut ready = Vec::new();
    loop {
        // len 包括已完成但还没取走的任务。上限约束的是整个集合，不需要先为每项 spawn。
        while jobs.len() < config.concurrency {
            let Some((index, service)) = pending.next() else {
                break;
            };
            // 同名绑定只在本轮有效。clone 共享客户端内部的连接池，原句柄下轮继续用。
            let client = client.clone();
            jobs.spawn(async move {
                let report = probe::probe(&client, service).await;
                (index, report)
            });
        }

        // 等待任意一项结束。空集合返回 None，此时上面的循环也找不到新服务了。
        let Some(result) = jobs.join_next().await else {
            break;
        };
        // result 是 Result<(usize, Report), JoinError>。HTTP 503 属于 Ok 中的记录。
        ready.push(result?);
    }

    // 每个下标唯一，不需要稳定排序。最后按值取出 Report，无须复制名字或错误。
    // 排序闭包接收 &(usize, Report)，所以 index 是 &usize，要用 * 复制出排序键。
    // 接下来 into_iter() 交出 (usize, Report)，map 的闭包可以直接移走 report。
    ready.sort_unstable_by_key(|(index, _)| *index);
    Ok(ready.into_iter().map(|(_, report)| report).collect())
}
