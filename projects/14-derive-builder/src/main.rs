//! 入口读取一份 UTF-8 文本。整份处理成功后才写标准输出，避免把部分结果当成成功。

#[cfg(test)]
mod expanded;
mod jobs;

use std::io::{self, Write};
use std::{env, fs, process::ExitCode};

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("derive-builder: {error}");
            ExitCode::FAILURE
        }
    }
}

/// 保留系统原生路径。不同类型的错误在命令行边界统一转换为可显示的消息。
fn run() -> Result<(), String> {
    let mut args = env::args_os().skip(1);
    let (Some(path), None) = (args.next(), args.next()) else {
        return Err("用法：derive-builder <输入文件>".into());
    };
    let input = fs::read_to_string(path).map_err(|error| error.to_string())?;
    let output = jobs::render(&input)?;
    io::stdout()
        .lock()
        .write_all(output.as_bytes())
        .map_err(|error| error.to_string())
}
