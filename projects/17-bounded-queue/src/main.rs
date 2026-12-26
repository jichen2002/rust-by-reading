//! 主线程读日志，另一条线程按服务名汇总最大延迟。队列限制尚未处理的样本数。

use bounded_queue::BoundedQueue;
use std::collections::BTreeMap;
use std::io::{self, BufRead, Write};
use std::{env, thread};

type Sample = (String, u64);

/// 每行两个字段。只有完整解析的样本才进入队列。
fn produce(queue: &BoundedQueue<Sample>) -> io::Result<()> {
    for (index, line) in io::stdin().lock().lines().enumerate() {
        let line = line?;
        let mut fields = line.split_whitespace();
        let invalid = || {
            io::Error::new(
                io::ErrorKind::InvalidData,
                format!("第 {} 行样本无效", index + 1),
            )
        };
        let (Some(name), Some(ms), None) = (fields.next(), fields.next(), fields.next()) else {
            return Err(invalid());
        };
        let ms = ms.parse().map_err(|_| invalid())?;
        queue
            .push((name.to_owned(), ms))
            .map_err(|_| io::Error::other("队列提前关闭"))?;
    }
    Ok(())
}

/// 独占汇总表，无须再加锁。BTreeMap 让输出按服务名排序。
fn consume(queue: &BoundedQueue<Sample>) -> BTreeMap<String, u64> {
    let mut peaks = BTreeMap::new();
    while let Some((name, ms)) = queue.pop() {
        // entry 按键访问或插入。or_insert 返回该位置的可变引用。
        let peak = peaks.entry(name).or_insert(ms);
        *peak = (*peak).max(ms);
    }
    peaks
}

fn main() -> io::Result<()> {
    let mut args = env::args_os().skip(1);
    let usage = || {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            "用法：bounded-queue <正整数容量>",
        )
    };
    let capacity = args
        .next()
        .ok_or_else(usage)?
        .to_str()
        .ok_or_else(usage)?
        .parse::<usize>()
        .map_err(|_| usage())?;
    if capacity == 0 || args.next().is_some() {
        return Err(usage());
    }

    let queue = BoundedQueue::new(capacity);
    // scope 结束前会回收作用域线程。两边只需共享借用局部队列。
    let peaks = thread::scope(|scope| -> io::Result<_> {
        let worker = scope.spawn(|| consume(&queue));
        // 这里刻意不用 ?。输入出错时也必须关闭队列，否则消费者会一直等下一条数据。
        let result = produce(&queue);
        queue.close();
        let peaks = worker
            .join()
            .map_err(|_| io::Error::other("汇总线程异常退出"))?;
        result?;
        Ok(peaks)
    })?;

    let mut out = io::stdout().lock();
    for (name, ms) in peaks {
        writeln!(out, "{name} {ms}")?;
    }
    Ok(())
}
