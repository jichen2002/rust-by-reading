//! 解析命令行，读取全部记录，输出指定路由最慢的请求。
//!
//! 从 main 的 Cli::parse 进入 run，再到 input.rs 看错误处理，最后读 query.rs 的筛选。

mod input;
mod query;

// 导入 clap 提供的派生宏和同名 trait。Parser 让 Cli 能调用 parse。
use clap::{Parser, Subcommand};
use std::error::Error;
use std::io::{self, Write};
use std::path::PathBuf;
use std::process::ExitCode;

/// 查询逐行存储的 JSON 访问日志
#[derive(Parser)]
struct Cli {
    // #[command] 是 clap 派生宏读取的辅助属性。这里要求选择一个子命令。
    #[command(subcommand)]
    command: Command,
}

/// 一个枚举变体对应一种子命令。当前只提供 query。
#[derive(Subcommand)]
enum Command {
    /// 查找指定路由最慢的请求，耗时并列时取最后一条
    Query {
        /// NDJSON 日志文件
        path: PathBuf,
        /// 要精确匹配的路由
        #[arg(long)]
        route: String,
    },
}

/// 加载成功后才输出一行 JSON。统一传播加载、编码和写入错误。
fn run(command: Command, mut out: impl Write) -> Result<(), Box<dyn Error>> {
    // Query 是唯一的变体，let 就能完整拆出两个字段。日后增加变体时需要覆盖新情况。
    let Command::Query { path, route } = command;
    // ? 遇到 LoadError 时借助 From 转成能容纳不同错误类型的 Box<dyn Error>。
    let rows = input::load(&path)?;
    let hit = query::slowest(&rows, &route);

    // hit 的类型是 Option<&Record>。serde_json 把 Some 编码为其内容，把 None 编码为 null。
    // to_writer 按值接收写入器，传 &mut out 就能在返回后继续借用同一个输出流。
    serde_json::to_writer(&mut out, &hit)?;
    writeln!(out)?;
    out.flush()?;
    Ok(())
}

/// clap 自行处理帮助和参数错误。运行阶段的错误写到标准错误流，以失败状态退出。
fn main() -> ExitCode {
    let cli = Cli::parse();
    match run(cli.command, io::stdout().lock()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("slowlog: {error}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn output_errors_reach_the_caller() {
        let command = Command::Query {
            path: PathBuf::from("fixtures/access.ndjson"),
            route: String::from("/login"),
        };
        // &mut [u8] 实现了 Write。容量为零的固定切片无法容纳第一条输出。
        let mut buffer = [];
        let error = run(command, &mut buffer[..]).unwrap_err();
        assert!(error.is::<serde_json::Error>());
    }
}
