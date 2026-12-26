//! 命令行入口。先核对参数，读完整份文件，再把同一对借用交给选定的搜索函数。
//! 三种实现都经由 write_lines 输出，方便只比较查找过程。

// 同一个 Cargo 包里有两个编译单元。这里通过库名 minigrep 引用 src/lib.rs 的 pub 函数。
// use 只把路径引入当前作用域，后面可以直接写 find_loop。
use minigrep::{find_iter, find_lazy, find_loop};
use std::io::{self, Write};
use std::{env, fs};

/// 枚举让一次运行只能选中一种实现。下面的 match 必须覆盖所有变体。
enum Mode {
    Loop,
    Iter,
    Lazy,
}

// 把错误类别 InvalidInput 和说明装成 io::Error。由调用方决定何时返回 Err。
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
    // args.next() 各自返回 Option<OsString>。元组模式同时取出两个拥有数据的值，
    // 只要有一个是 None，let ... else 就进入必须离开当前控制流的分支。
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
    // is_some 只问是否有值。多取一次就能发现多余参数，无需先把全部参数放进向量。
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

/// 按值接收一个可以交给 for 的值。impl 允许调用者选具体类型，IntoIterator
/// 提供转换方法，Item = &'a str 限定每项都是借来的行。详见导读第 5 节。
fn write_lines<'a>(lines: impl IntoIterator<Item = &'a str>) -> io::Result<()> {
    let mut out = io::stdout().lock();
    for line in lines {
        // 惰性版在 for 取下一行时继续筛选。写入失败就提前退出，不再请求后续行。
        writeln!(out, "{line}")?;
    }
    Ok(())
}
