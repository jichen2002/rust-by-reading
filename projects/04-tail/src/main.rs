//! 解析行数，按是否提供路径选择文件或标准输入，最终统一写到标准输出。

use std::fs::File;
use std::io::{self, BufReader};
use tail::{read_tail, write_tail};

fn usage() -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidInput,
        "用法：tail <非负行数> [文件路径]",
    )
}

fn main() -> io::Result<()> {
    let mut args = std::env::args_os().skip(1);
    let Some(raw) = args.next() else {
        return Err(usage());
    };
    // to_str 得到 Option<&str>。传给 ok_or_else 的是函数项 usage，只有 None 时才调用它。
    // 转为 io::Result<&str> 后再用 ? 提前返回错误，成功时 count 借用 raw。
    let count = raw.to_str().ok_or_else(usage)?;
    // bytes 逐个给出 u8，all 遇到首个非数字就返回 false。空串没有反例，会通过这一关。
    if !count.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err(usage());
    }
    // parse 检查空串与 usize 的范围。map_err 把解析错误转成统一的用法提示。
    let limit = count.parse::<usize>().map_err(|_| usage())?;
    // 这里路径仍是 Option<OsString>，只把需要解析成数字的参数转换为 UTF-8。
    let path = args.next();
    if args.next().is_some() {
        return Err(usage());
    }

    // 两个输入的具体类型不同。分别调用泛型函数后，两条路径都交回 Window<String>。
    let window = match path {
        Some(path) => read_tail(BufReader::new(File::open(path)?), limit)?,
        None => read_tail(io::stdin().lock(), limit)?,
    };
    write_tail(window, io::stdout().lock())
}
