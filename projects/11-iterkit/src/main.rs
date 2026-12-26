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

/// 不指定上限时处理到文件末尾。输出已经写出的增量后，首个坏样本会让程序失败。
fn main() -> io::Result<()> {
    let mut args = env::args_os().skip(1);
    let path = args.next().ok_or_else(usage)?;
    let limit = match args.next() {
        Some(s) => s.to_str().ok_or_else(usage)?.parse().map_err(|_| usage())?,
        None => usize::MAX,
    };
    if args.next().is_some() {
        return Err(usage());
    }

    let source = samples(BufReader::new(File::open(path)?));
    let mut out = io::stdout().lock();
    // take 限制输出项。for 在拿到 Some 时拆掉外层，? 再处理里面的 Result。
    for item in Deltas::new(source).take(limit) {
        let delta = item?;
        let state = if delta.reset { "reset" } else { "ok" };
        writeln!(out, "{} {state}", delta.bytes)?;
    }
    Ok(())
}
