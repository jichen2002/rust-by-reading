//! 保留原始字节送进 FFI。先转换成 String 会在进入 C 之前就拒绝非法 UTF-8。

use std::io::{self, Read, Write};

fn main() -> io::Result<()> {
    let mut bytes = Vec::new();
    // Read::read_to_end 向 Vec<u8> 追加原始字节，遇到 EOF 才成功返回。
    // ? 取出本次新增的字节数，分号丢弃这个 usize。数据留在 bytes 里。
    io::stdin().lock().read_to_end(&mut bytes)?;
    // &bytes 可转成 &[u8]，调用不会取走向量。map_err 只把 C 状态码换成 io::Error，
    // 后面的 ? 才决定是取出 Stats，还是提前从 main 返回错误。
    let stats = rust_ffi::measure(&bytes).map_err(|code| match code {
        2 => io::Error::new(io::ErrorKind::InvalidData, "输入不是合法的 UTF-8"),
        other => io::Error::other(format!("跨语言调用失败，状态码 {other}")),
    })?;
    // writeln! 借助 Write 写入锁定的标准输出。尾表达式把写出结果直接交还调用方。
    writeln!(
        io::stdout().lock(),
        "lines={} scalars={} bytes={}",
        stats.lines,
        stats.scalars,
        stats.bytes
    )
}
