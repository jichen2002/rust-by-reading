//! 从 UTF-8 文件读取一批报价请求。报价服务完全在本机运行，不需要网络。
//! 先看 service.rs 的 Service，再看 catalog.rs 的基础实现和组合顺序。

// mod 把两个文件纳入这个二进制 crate，catalog 可通过 crate::service 使用另一模块的接口。
mod catalog;
mod service;

use std::io::{self, Write};
use std::{env, fs, process::ExitCode};

// Tokio 的属性宏生成同步入口，用当前线程运行异步主体。
// main 把 run 的 Result 转为进程退出状态，失败时另将文字诊断写到标准错误。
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
    // 文件名保持 OsString，只有文件内容必须是 UTF-8。同步读写放在整批异步处理的两端。
    let input = fs::read_to_string(path).map_err(|e| e.to_string())?;
    // .await 先得到 Result<String, String>，? 才取出整批报告或从 run 提前返回。
    let output = catalog::quote_batch(&input).await?;
    io::stdout()
        .lock()
        .write_all(output.as_bytes())
        .map_err(|e| e.to_string())
}
