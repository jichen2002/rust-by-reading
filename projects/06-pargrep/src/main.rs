//! 用固定数量的工作线程查找多个文件中的字面子串。
//!
//! 从 main 看一条路径如何移入任务，再看 search 返回的文本归谁所有。
//! 只有主线程调用 write_reports，输出顺序由参数决定。

// mod 声明一个子模块。编译器在同目录的 pool.rs 中找到它的定义。
mod pool;

use pool::ThreadPool;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::{Arc, mpsc::Receiver};
use std::{env, fs};

/// 一行最多产生一个命中。行号从 1 开始，文本不包含行结束符。
struct Hit {
    number: usize,
    text: String,
}

/// 即使打开文件失败，也要把路径和错误一起带回主线程。
struct Report {
    path: PathBuf,
    hits: io::Result<Vec<Hit>>,
}

/// 借用路径和查询词，返回独立于文件缓冲区的命中行。读取或解码失败时返回错误。
fn search(path: &Path, query: &str) -> io::Result<Vec<Hit>> {
    let text = fs::read_to_string(path)?;
    let mut hits = Vec::new();
    // enumerate 在筛选之前给每一行配上从 0 开始的序号，包括未命中的行。
    for (index, line) in text.lines().enumerate() {
        if line.contains(query) {
            hits.push(Hit {
                number: index + 1,
                // line: &str 借用了局部的 text。只复制命中行，返回后就能释放整份文件。
                text: line.to_owned(),
            });
        }
    }
    Ok(hits)
}

/// 顺序取出每份报告。文件错误只改变最终状态，通道或写入错误会提前结束输出。
fn write_reports(
    replies: Vec<Receiver<Report>>,
    mut out: impl Write,
    mut err: impl Write,
) -> io::Result<ExitCode> {
    let mut status = ExitCode::SUCCESS;
    for reply in replies {
        // recv 可能阻塞。外层 Result 表示报告能否送达，内层 hits 记录搜索成败。
        // 用 ? 传播通道错误。若对 hits 也用 ?，就会在首个坏文件处放弃后续报告。
        let Report { path, hits } = reply
            .recv()
            .map_err(|_| io::Error::other("工作线程未返回报告"))?;
        match hits {
            Ok(lines) => {
                // 按值遍历 Vec<Hit>，每轮用结构体模式把字段移到局部变量，text 是 String。
                for Hit { number, text } in lines {
                    writeln!(out, "{}:{number}:{text}", path.display())?;
                }
            }
            Err(error) => {
                writeln!(err, "pargrep: {}: {error}", path.display())?;
                status = ExitCode::FAILURE;
            }
        }
    }
    Ok(status)
}

/// 所有格式错误共用一条用法提示，路径保持操作系统原来的表示。
fn usage() -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidInput,
        "用法：pargrep <线程数> <查询词> <文件路径>...",
    )
}

/// 本例为简化按序输出，选择先提交全部文件，再按输入顺序等待。返回值区分完成后汇总的退出状态和提前中止的错误。
fn main() -> io::Result<ExitCode> {
    let mut args = env::args_os().skip(1);
    let (Some(size), Some(query)) = (args.next(), args.next()) else {
        return Err(usage());
    };
    // to_str 返回 Option<&str>，parse 返回 Result。两步失败时都报告用法。
    let size = size
        .to_str()
        .ok_or_else(usage)?
        .parse::<usize>()
        .map_err(|_| usage())?;
    // Arc<str> 让多个任务共同拥有一份只读文本。这里把命令行借用转换为独立的存储。
    let query: Arc<str> = Arc::from(query.to_str().ok_or_else(usage)?);
    // map 接收函数项 PathBuf::from，把剩余的 OsString 逐个转为拥有路径的 PathBuf。
    // collect 消费迭代器，目标类型从左边的 Vec<PathBuf> 得到。
    let paths: Vec<PathBuf> = args.map(PathBuf::from).collect();
    if paths.is_empty() {
        return Err(usage());
    }

    let pool = ThreadPool::new(size)?;
    let mut replies = Vec::new();
    for path in paths {
        // 新的 query 遮蔽循环外的名字。每次只增加引用计数，原句柄留给下一轮。
        let query = Arc::clone(&query);
        // move 把 path 和这次克隆的句柄装进闭包。|| 之间为空，工作线程无须传参。
        let reply = pool.submit(move || {
            // 先短暂借用两个值，search 返回后就能把 path 移入报告。
            let hits = search(&path, &query);
            Report { path, hits }
        })?;
        // 这里只保存接收端。如果现在就调用 recv，下一个文件得等本次搜索结束。
        replies.push(reply);
    }
    // 两个 Write 参数可以分别接收不同类型。测试用两个 Vec<u8> 代替终端。
    // 无论正常返回还是 ? 提前返回，pool 离开作用域时都会执行 Drop。
    write_reports(replies, io::stdout().lock(), io::stderr())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;

    /// 用明确的发送顺序模拟第二个文件先完成，无须依赖两个文件的读取速度。
    #[test]
    fn output_follows_input_order_even_when_reports_arrive_in_reverse() {
        // 各建一条只传 Report 的通道。发送先后由下面两次 send 固定，输出顺序由 vec![a, b] 决定。
        let (first, a) = mpsc::channel();
        let (second, b) = mpsc::channel();
        let report = |name: &str| Report {
            path: name.into(),
            hits: Ok(vec![Hit {
                number: 1,
                text: String::from("hit"),
            }]),
        };
        second.send(report("b")).unwrap();
        first.send(report("a")).unwrap();

        let mut out = Vec::new();
        let mut err = Vec::new();
        let status = write_reports(vec![a, b], &mut out, &mut err).unwrap();
        assert_eq!(status, ExitCode::SUCCESS);
        assert_eq!(out, b"a:1:hit\nb:1:hit\n");
        assert!(err.is_empty());
    }

    #[test]
    fn a_lost_report_is_different_from_a_file_error() {
        let (sender, reply) = mpsc::channel();
        drop(sender);
        // 发送方直接消失，连一份含错误的报告都没有。调用方应收到外层 Err。
        // io::sink() 返回丢弃所写字节的 Write 实现，让测试只关注错误返回值。
        let error = write_reports(vec![reply], io::sink(), io::sink()).unwrap_err();
        assert!(error.to_string().contains("工作线程未返回报告"));
    }
}
