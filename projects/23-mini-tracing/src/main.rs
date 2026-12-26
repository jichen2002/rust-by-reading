//! 每行请求交给独立的 Tokio 任务，子任务统计 UTF-8 字节。
//! 任务并发执行，最后按输入顺序打印每个请求收集的路径。
use mini_tracing::{Instrument, Span, instrument, span_name};
use std::io::{self, BufRead, Write};

const ROOT: &str = span_name!(" HTTP ");

/// 只在带上下文的轮询中调用。
fn path() -> String {
    Span::current()
        .expect("当前任务已绑定根跨度")
        .path()
        .to_owned()
}

#[instrument]
async fn measure(body: String) -> String {
    tokio::task::yield_now().await;
    format!("{} bytes={}", path(), body.len())
}

#[instrument]
async fn handle(body: String) -> io::Result<[String; 3]> {
    let begin = format!("{} begin", path());
    // spawn 提交的是独立 Future。显式复制当前上下文，给子任务每次 poll 都装上它。
    let parent = Span::current().expect("handle 由属性宏包装");
    let child = tokio::spawn(measure(body).instrument(parent));
    let measured = child.await.map_err(io::Error::other)?;
    let end = format!("{} end", path());
    Ok([begin, measured, end])
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> io::Result<()> {
    // 先校验所有输入。空行是合法请求，保留空格但不统计行末的 LF、CRLF。
    let bodies = io::stdin().lock().lines().collect::<io::Result<Vec<_>>>()?;
    let mut tasks = Vec::new();
    for (i, body) in bodies.into_iter().enumerate() {
        let root = Span::root(&format!("{ROOT}-{}", i + 1));
        tasks.push(tokio::spawn(handle(body).instrument(root)));
    }
    let mut reports = Vec::new();
    for task in tasks {
        // 第一个 ? 处理 Tokio 的 JoinError，第二个处理 handle 内部的 IO 错误。
        reports.push(task.await.map_err(io::Error::other)??);
    }
    let mut out = io::stdout().lock();
    for report in reports {
        for line in report {
            writeln!(out, "{line}")?;
        }
    }
    out.flush()
}
