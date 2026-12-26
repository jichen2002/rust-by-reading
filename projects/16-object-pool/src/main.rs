//! 入口读取一份 UTF-8 文本。整份处理成功后才写标准输出，避免把部分结果当成成功。

// mod query 加载同一二进制 crate 的 query.rs。它再从包里的 object_pool 库引入通用守卫。
mod query;

use std::io::{self, Write};
use std::{env, fs, process::ExitCode};

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("object-pool: {error}");
            ExitCode::FAILURE
        }
    }
}

/// 保留系统原生路径。不同类型的错误在命令行边界统一转换为可显示的消息。
fn run() -> Result<(), String> {
    let mut args = env::args_os().skip(1);
    // 同时检查首个参数存在、下个参数不存在。保留 OsString 交给文件系统。
    let (Some(path), None) = (args.next(), args.next()) else {
        return Err("用法：object-pool <输入文件>".into());
    };
    let input = fs::read_to_string(path).map_err(|error| error.to_string())?;
    // encode 暂借输入，返回自己拥有的 String。? 在坏行处把错误传给 main，跳过写出。
    let output = query::encode(&input)?;
    // as_bytes 只借出 UTF-8 字节。Write::write_all 尝试写完，map_err 把 IO 错误转成字符串。
    io::stdout()
        .lock()
        .write_all(output.as_bytes())
        .map_err(|error| error.to_string())
}
