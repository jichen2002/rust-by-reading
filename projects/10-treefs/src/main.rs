//! 入口读取一份 UTF-8 文本。整份处理成功后才写标准输出，避免把部分结果当成成功。

// mod 把同目录的 tree.rs 纳入当前二进制 crate。外层只调用它公开的 replay，节点类型留在模块内部。
mod tree;

use std::io::{self, Write};
use std::{env, fs, process::ExitCode};

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("treefs: {error}");
            ExitCode::FAILURE
        }
    }
}

/// 保留系统原生路径。不同类型的错误在命令行边界统一转换为可显示的消息。
fn run() -> Result<(), String> {
    let mut args = env::args_os().skip(1);
    // 两次 next 把参数数量也编码进模式。第一个 Some 取出 OsString，第二个 None 排除多余参数。
    let (Some(path), None) = (args.next(), args.next()) else {
        return Err("用法：treefs <输入文件>".into());
    };
    // read_to_string 读出 UTF-8 文本，失败时 map_err 调用 to_string 取得错误的文本表示，统一成 String。
    let input = fs::read_to_string(path).map_err(|error| error.to_string())?;
    let output = tree::replay(&input)?;
    // replay 全部成功后才开始写。Write::write_all 接收字节切片，尾表达式把写入结果交还给 main。
    io::stdout()
        .lock()
        .write_all(output.as_bytes())
        .map_err(|error| error.to_string())
}
