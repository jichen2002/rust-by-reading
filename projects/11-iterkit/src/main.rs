//! 命令行只负责接线。samples 解析，Deltas 计算，take 决定需求量，for 负责驱动。

use iterkit::{Deltas, samples};
use std::env;
use std::fs::File;
use std::io::{self, BufReader, Write};

fn usage() -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidInput,
        "用法：iterkit <采样文件> [输出区间数]",
    )
}

/// 不指定上限时一直处理到文件末尾或首个错误。遇到坏样本时，已经写出的增量不会撤回。
fn main() -> io::Result<()> {
    let mut args = env::args_os().skip(1);
    // 路径保留为 OsString。把函数项 usage 传给 ok_or_else，只有缺少路径时才调用。
    let path = args.next().ok_or_else(usage)?;
    // 解析区间数前先用 to_str 借出 &str。这里 None 分支的 usize::MAX 和后面的 take
    // 共同确定 parse 的目标是 usize。map_err 忽略整数错误的细节，返回统一的用法提示。
    let limit = match args.next() {
        Some(s) => s.to_str().ok_or_else(usage)?.parse().map_err(|_| usage())?,
        None => usize::MAX,
    };
    if args.next().is_some() {
        return Err(usage());
    }

    // File::open 现在就可能失败，BufReader<File> 随后移入 samples。即使 take(0) 也不会跳过打开文件。
    let source = samples(BufReader::new(File::open(path)?));
    let mut out = io::stdout().lock();
    // take 限制输出项。for 在拿到 Some 时拆掉外层，? 再处理里面的 Result。
    for item in Deltas::new(source).take(limit) {
        let delta = item?;
        // if 表达式的两个分支都是字符串字面量，state 的类型为 &'static str。
        let state = if delta.reset { "reset" } else { "ok" };
        writeln!(out, "{} {state}", delta.bytes)?;
    }
    Ok(())
}
