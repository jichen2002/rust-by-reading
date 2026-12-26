//! 逐页模拟打印队列，每打印一页就让其他任务运行。先校验所有任务，再开始输出。
use mini_executor::{Executor, YieldOnce};
use std::{
    cell::RefCell,
    io::{self, BufRead, Write},
};

/// 解析“名称 页数”。限制单份页数，避免笔误导致极长输出。
fn parse(line: &str, number: usize) -> io::Result<(&str, u16)> {
    let mut words = line.split_whitespace();
    let error = || {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("第 {number} 行应为名称和页数 1..=1000"),
        )
    };
    let (Some(name), Some(pages), None) = (words.next(), words.next(), words.next()) else {
        return Err(error());
    };
    let pages = pages.parse::<u16>().map_err(|_| error())?;
    if !(1..=1000).contains(&pages) {
        return Err(error());
    }
    Ok((name, pages))
}

fn main() -> io::Result<()> {
    // 所有任务都在当前线程按顺序被轮询。RefCell 运行时检查独占借用。
    let printed = RefCell::new(Vec::new());
    let mut executor = Executor::default();
    for (i, line) in io::stdin().lock().lines().enumerate() {
        let line = line?;
        let (name, pages) = parse(&line, i + 1)?;
        // 每轮的 line 都会被释放，因此任务取得自己的名字。共享的只有输出引用。
        let name = name.to_owned();
        let output = &printed;
        executor.spawn(async move {
            for page in 1..=pages {
                output.borrow_mut().push(format!("{name} {page}/{pages}"));
                // 上一条语句末尾已经释放独占借用，其他任务也可以写。
                if page < pages {
                    YieldOnce::default().await;
                }
            }
        });
    }
    executor.run();

    // 执行结束再统一写出，避免同步标准输出阻塞执行器里的其他任务。
    let mut out = io::stdout().lock();
    for line in printed.into_inner() {
        writeln!(out, "{line}")?;
    }
    out.flush()
}
