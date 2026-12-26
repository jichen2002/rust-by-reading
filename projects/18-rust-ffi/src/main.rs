//! 保留原始字节送进 FFI。先转换成 String 会在进入 C 之前就拒绝非法 UTF-8。

use std::io::{self, Read, Write};

fn main() -> io::Result<()> {
    let mut bytes = Vec::new();
    io::stdin().lock().read_to_end(&mut bytes)?;
    let stats = rust_ffi::measure(&bytes).map_err(|code| match code {
        2 => io::Error::new(io::ErrorKind::InvalidData, "输入不是合法的 UTF-8"),
        other => io::Error::other(format!("跨语言调用失败，状态码 {other}")),
    })?;
    writeln!(
        io::stdout().lock(),
        "lines={} scalars={} bytes={}",
        stats.lines,
        stats.scalars,
        stats.bytes
    )
}
