//! 命令行入口。先核对参数，读完整份文件，再把同一对借用交给选定的搜索函数。
//! 三种实现都经由 write_lines 输出，方便只比较查找过程。

// 从同一 package 的库中导入三个公开函数，定义见 src/lib.rs。
use minigrep::{find_iter, find_lazy, find_loop};
use std::io::{self, Write};
use std::{env, fs};

/// 枚举让一次运行只能选中一种实现。下面的 match 必须覆盖所有变体。
enum Mode {
    Loop,
    Iter,
    Lazy,
}

fn usage() -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidInput,
        "用法：minigrep <查询词> <文件路径> [loop|iter|lazy]",
    )
}

fn main() -> io::Result<()> {
    // 第一个参数通常是程序名。args_os 保留系统路径的原始表示。
    // next 会推进迭代器，因此 args 必须可变。参数用尽时 next 返回 None。
    let mut args = env::args_os().skip(1);
    let (Some(query), Some(path)) = (args.next(), args.next()) else {
        return Err(usage());
    };

    // 文件路径不必转成 UTF-8。查询词需要是文本，to_str 成功时从原参数借出 &str。
    // 新的 query 遮蔽了旧名字，持有字符的原参数仍在这个作用域里。
    let Some(query) = query.to_str() else {
        return Err(usage());
    };

    // Some(name) 后的 if 是匹配守卫。没有第三个参数时默认使用惰性版。
    let mode = match args.next() {
        Some(name) if name == "loop" => Mode::Loop,
        Some(name) if name == "iter" => Mode::Iter,
        Some(name) if name == "lazy" => Mode::Lazy,
        None => Mode::Lazy,
        _ => return Err(usage()),
    };
    if args.next().is_some() {
        return Err(usage());
    }

    // ? 在打开、读取或 UTF-8 解码失败时提前返回。text 持有整份文件内容。
    let text = fs::read_to_string(path)?;
    match mode {
        Mode::Loop => write_lines(find_loop(&text, query)),
        Mode::Iter => write_lines(find_iter(&text, query)),
        Mode::Lazy => write_lines(find_lazy(&text, query)),
    }
}

/// 接受所有能通过 for 逐个给出 &str 的值，既可以是向量，也可以是迭代器。
fn write_lines<'a>(lines: impl IntoIterator<Item = &'a str>) -> io::Result<()> {
    let mut out = io::stdout().lock();
    for line in lines {
        // 惰性版在 for 取下一行时继续筛选。写入失败就提前退出，不再请求后续行。
        writeln!(out, "{line}")?;
    }
    Ok(())
}
