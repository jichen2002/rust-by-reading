//! 从 UTF-8 文件读取一批报价请求。报价服务完全在本机运行，不需要网络。
//! 先看 service.rs 的 Service，再看 catalog.rs 的基础实现和组合顺序。

mod catalog;
mod service;

use std::io::{self, Write};
use std::{env, fs, process::ExitCode};

#[tokio::main(flavor = "current_thread")]
async fn main() -> ExitCode {
    match run().await {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("mini-service: {error}");
            ExitCode::FAILURE
        }
    }
}

/// 只接受一个文件路径。输入全部校验后开始并发处理，全部任务返回后按顺序输出。
async fn run() -> Result<(), String> {
    let mut args = env::args_os().skip(1);
    let (Some(path), None) = (args.next(), args.next()) else {
        return Err("用法：mini-service <输入文件>".into());
    };
    let input = fs::read_to_string(path).map_err(|e| e.to_string())?;
    let output = catalog::quote_batch(&input).await?;
    io::stdout()
        .lock()
        .write_all(output.as_bytes())
        .map_err(|e| e.to_string())
}
