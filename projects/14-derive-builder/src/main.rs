//! 入口读取一份 UTF-8 文本。整份处理成功后才写标准输出，避免把部分结果当成成功。

// 只有编译本程序的单元测试时才加载 expanded.rs。正常的 CLI 使用 jobs.rs 中的派生版。
#[cfg(test)]
mod expanded;
mod jobs;

use std::io::{self, Write};
use std::{env, fs, process::ExitCode};

fn main() -> ExitCode {
    // 把 Result 转成进程退出码。eprintln! 只写标准错误，标准输出留给完整报告。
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
    // 两次 next 恰好匹配一个 OsString。文件路径本身无需转成 UTF-8。
    let (Some(path), None) = (args.next(), args.next()) else {
        return Err("用法：derive-builder <输入文件>".into());
    };
    // read_to_string 要求文件内容是 UTF-8。map_err 只转换错误，? 在失败时退出 run。
    let input = fs::read_to_string(path).map_err(|error| error.to_string())?;
    let output = jobs::render(&input)?;
    // Write::write_all 尝试写完全部字节。末尾 map_err 把写入错误也统一成 String。
    io::stdout()
        .lock()
        .write_all(output.as_bytes())
        .map_err(|error| error.to_string())
}
