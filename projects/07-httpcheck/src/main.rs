//! 命令行只负责读入配置、提供 Ctrl+C 信号、输出结果和决定退出码。

use std::env;
use std::fs;
use std::io::{self, Write};
use std::process::ExitCode;

use httpcheck::{Batch, Config, Error};

// 属性宏生成同步入口，创建单线程 Tokio 运行时并驱动下面的异步代码。
// 一条线程足以在多个等待网络的任务之间切换。
#[tokio::main(flavor = "current_thread")]
async fn main() -> ExitCode {
    match command().await {
        Ok(code) => code,
        Err(error) => {
            eprintln!("httpcheck: {error}");
            ExitCode::from(2)
        }
    }
}

/// 只接受一个配置文件路径。报告按整批写出，信号和命令本身的错误写入标准错误。
async fn command() -> Result<ExitCode, Error> {
    let mut args = env::args_os().skip(1);
    // 两次 next 分别检查必需的路径和多余的参数。path 是 OsString，文件名无须能转成 UTF-8。
    let (Some(path), None) = (args.next(), args.next()) else {
        return Err("用法：httpcheck <配置文件.json>".into());
    };
    // 只在启动阶段同步读取一份小配置，此时还没有其他请求需要这个线程推进。
    // 内层 ? 取出 String，& 让 parse 借用它。外层 ? 取出拥有数据的 Config，语句结束就能释放原文。
    let config = Config::parse(&fs::read_to_string(path)?)?;
    // 把等待信号的 Future 传进去。在这里先 await 就要等用户按键后才会开始检查。
    match httpcheck::run(config, tokio::signal::ctrl_c()).await? {
        Batch::Finished(reports) => {
            let mut out = io::stdout().lock();
            let mut code = ExitCode::SUCCESS;
            for report in reports {
                writeln!(out, "{report}")?;
                if !report.healthy() {
                    code = ExitCode::from(1);
                }
            }
            // std::io::Write 的 flush 把缓冲区交给底层输出。失败时 ? 仍能让 main 报告写出错误。
            out.flush()?;
            Ok(code)
        }
        Batch::Cancelled => {
            eprintln!("httpcheck: 已取消本批检查");
            Ok(ExitCode::from(130))
        }
    }
}
