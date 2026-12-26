//! 一行是一批采样。每批作为独立任务求和，主线程按输入顺序接收各批结果。

use mini_runtime::{Runtime, YieldOnce};
use std::io::{self, BufRead, Write};

/// 把运算切成若干步。真实计算通常按更大的批次让出，本例用每项一次便于跟踪调度。
async fn sum(values: Vec<u64>) -> u128 {
    let mut total = 0;
    for value in values {
        total += u128::from(value);
        YieldOnce::default().await;
    }
    total
}

fn main() -> io::Result<()> {
    let mut runtime = Runtime::new(2)?;
    let mut replies = Vec::new();
    for (index, line) in io::stdin().lock().lines().enumerate() {
        let line = line?;
        let mut fields = line.split_whitespace();
        let invalid = || {
            io::Error::new(
                io::ErrorKind::InvalidData,
                format!("第 {} 行需要批次名和非负整数", index + 1),
            )
        };
        let name = fields.next().ok_or_else(invalid)?.to_owned();
        let values = fields
            .map(str::parse::<u64>)
            .collect::<Result<Vec<_>, _>>()
            .map_err(|_| invalid())?;
        if values.is_empty() {
            return Err(invalid());
        }
        // sum(values) 创建 Future，spawn 提交工作。名称由主线程保留。
        replies.push((name, runtime.spawn(sum(values))));
    }
    let mut out = io::stdout().lock();
    for (name, reply) in replies {
        // 阻塞等待发生在主线程。工作线程继续处理其他可运行任务。
        let total = reply
            .recv()
            .map_err(|_| io::Error::other("任务未返回结果"))?;
        writeln!(out, "{name} {total}")?;
    }
    Ok(())
}
