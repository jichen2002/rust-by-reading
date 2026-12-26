//! 每行请求交给独立的 Tokio 任务，子任务统计 UTF-8 字节。
//! 任务并发执行，最后按输入顺序打印每个请求收集的路径。
// 大写 Instrument 是扩展 trait，引入后才能写 .instrument(span)。
// 小写 instrument 是属性宏，span_name! 是函数式过程宏，两者都在编译时展开。
use mini_tracing::{Instrument, Span, instrument, span_name};
use std::io::{self, BufRead, Write};

const ROOT: &str = span_name!(" HTTP ");

/// 只在带上下文的轮询中调用。
fn path() -> String {
    // current 克隆当前跨度的句柄。path() 借出的 &str 依赖临时句柄，
    // 因此用 to_owned 复制出可以在函数返回后保留的 String。
    Span::current()
        .expect("当前任务已绑定根跨度")
        .path()
        .to_owned()
}

#[instrument]
async fn measure(body: String) -> String {
    // 主动让出一次调度机会。恢复后重新读路径，检查此时的身份。
    tokio::task::yield_now().await;
    format!("{} bytes={}", path(), body.len())
}

#[instrument]
async fn handle(body: String) -> io::Result<[String; 3]> {
    let begin = format!("{} begin", path());
    // spawn 提交的是独立 Future。显式复制当前上下文，给子任务每次 poll 都装上它。
    let parent = Span::current().expect("handle 由属性宏包装");
    let child = tokio::spawn(measure(body).instrument(parent));
    // measure 的输出是 String，等待 JoinHandle<String> 得到 Result<String, JoinError>。
    // io::Error::other 作为函数传给 map_err，只有任务失败才转换错误。
    let measured = child.await.map_err(io::Error::other)?;
    let end = format!("{} end", path());
    Ok([begin, measured, end])
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> io::Result<()> {
    // 先校验所有输入。空行是合法请求，保留空格但不统计行末的 LF、CRLF。
    // BufRead::lines 产生 io::Result<String>，collect 按首个错误短路。
    // ? 成功后拿到 Vec<String>，此时才进入提交循环。
    let bodies = io::stdin().lock().lines().collect::<io::Result<Vec<_>>>()?;
    let mut tasks = Vec::new();
    for (i, body) in bodies.into_iter().enumerate() {
        let root = Span::root(&format!("{ROOT}-{}", i + 1));
        tasks.push(tokio::spawn(handle(body).instrument(root)));
    }
    let mut reports = Vec::new();
    for task in tasks {
        // task.await 得到 Result<io::Result<[String; 3]>, JoinError>。map_err 只转换最外层错误。
        // 第一个 ? 取出内层 io::Result，第二个 ? 才拿到报告数组。任一失败都离开 main。
        reports.push(task.await.map_err(io::Error::other)??);
    }
    let mut out = io::stdout().lock();
    // 每份报告是 [String; 3]。内外两层都按值遍历，依次取出数组和里面的三个字符串。
    for report in reports {
        for line in report {
            writeln!(out, "{line}")?;
        }
    }
    out.flush()
}
