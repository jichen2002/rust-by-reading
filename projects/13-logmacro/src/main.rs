//! 从标准输入读取路径和毫秒数。以 500 ms 划分级别，逐条写 JSON 日志。

use logmacro::event;
use std::io::{self, BufRead, Write};

fn main() -> io::Result<()> {
    let mut out = io::stdout().lock();
    for (index, line) in io::stdin().lock().lines().enumerate() {
        let line = line?;
        let mut parts = line.split_whitespace();
        let bad = || {
            io::Error::new(
                io::ErrorKind::InvalidData,
                format!("第 {} 行需要路径和毫秒数", index + 1),
            )
        };
        let (Some(path), Some(ms), None) = (parts.next(), parts.next(), parts.next()) else {
            return Err(bad());
        };
        let ms = ms.parse::<u64>().map_err(|_| bad())?;
        // Warn 和 Info 作为标识符交给宏，在展开时拼到 Level:: 后面。
        // 每个分支在运行时写一条日志。? 处理的是 emit 返回的 io::Result<()>。
        if ms >= 500 {
            event!(&mut out, Warn, "慢请求", route = path, elapsed_ms = ms)?;
        } else {
            event!(&mut out, Info, "请求", route = path, elapsed_ms = ms)?;
        }
    }
    out.flush()
}
