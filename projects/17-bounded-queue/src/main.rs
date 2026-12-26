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
        // 三次 next 匹配两个非空白片段和一个 None。名字和耗时暂时都是借自 line 的 &str。
        let (Some(name), Some(ms), None) = (fields.next(), fields.next(), fields.next()) else {
            return Err(invalid());
        };
        // 下方 push 需要 Sample，元组的第二项要求 u64，由此推断 parse 的目标类型。
        // map_err 只在解析失败时调用 invalid，用行号替换原始整数错误。
        let ms = ms.parse().map_err(|_| invalid())?;
        queue
            // to_owned 让服务名脱离这一行。关闭时 Err 会交回整份样本，这里用 _ 丢弃它。
            .push((name.to_owned(), ms))
            .map_err(|_| io::Error::other("队列提前关闭"))?;
    }
    Ok(())
}

/// 独占汇总表，无须再加锁。BTreeMap 让输出按服务名排序。
fn consume(queue: &BoundedQueue<Sample>) -> BTreeMap<String, u64> {
    let mut peaks = BTreeMap::new();
    // 每轮调用一次 pop，把 Some 内的元组按值拆开。关闭并排空后得到 None，结束循环。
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
    // 前两个 ok_or_else 分别处理缺参数和无法转成 UTF-8。usage 不捕获变量，
    // 闭包值可复制，所以多次传给 ok_or_else 后仍可在 map_err 中调用。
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
    // |scope| -> io::Result<_> 标注闭包的返回类型。Ok(peaks) 决定 _ 是 BTreeMap<String, u64>。
    let peaks = thread::scope(|scope| -> io::Result<_> {
        let worker = scope.spawn(|| consume(&queue));
        // 这里刻意不用 ?。输入出错时也必须关闭队列，否则消费者会一直等下一条数据。
        let result = produce(&queue);
        queue.close();
        // join 按值取走句柄。线程正常返回时得到 Ok(汇总表)，panic 展开到线程边界才得到 Err。
        let peaks = worker
            .join()
            .map_err(|_| io::Error::other("汇总线程异常退出"))?;
        result?;
        Ok(peaks)
    })?;

    let mut out = io::stdout().lock();
    // 按值遍历 BTreeMap 会依次取走条目，顺序由键的 Ord 决定，与入队先后无关。
    for (name, ms) in peaks {
        writeln!(out, "{name} {ms}")?;
    }
    Ok(())
}
