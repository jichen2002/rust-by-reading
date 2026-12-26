//! 逐页模拟打印队列，每打印一页就让其他任务运行。先校验所有任务，再开始输出。
use mini_executor::{Executor, YieldOnce};
use std::{
    cell::RefCell,
    io::{self, BufRead, Write},
};

/// 解析“名称 页数”。唯一的输入引用是 line，因此返回的名称切片也从这一行借出。
/// 限制单份页数，避免笔误导致极长输出。
fn parse(line: &str, number: usize) -> io::Result<(&str, u16)> {
    let mut words = line.split_whitespace();
    // 闭包借用行号，只有调用 error() 才会分配诊断文字。三个失败分支共用它。
    let error = || {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("第 {number} 行应为名称和页数 1..=1000"),
        )
    };
    // next 依次取词。模式要求前两项存在且没有第三项，因此多一个字段也算失败。
    let (Some(name), Some(pages), None) = (words.next(), words.next(), words.next()) else {
        return Err(error());
    };
    // 用同名变量把 &str 换成 u16。map_err 的 _ 忽略具体解析错误，改用带行号的诊断。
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
    // BufRead::lines 按行产生 io::Result<String>，enumerate 再配上从零开始的序号。
    // 任一行读取或解析失败都从 main 提前返回，已经登记的任务还没被轮询。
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
    // into_inner 消耗 RefCell，交还 Vec<String>。按值遍历时每轮拿到一个 String。
    for line in printed.into_inner() {
        writeln!(out, "{line}")?;
    }
    out.flush()
}
