//! 从标准输入读取路径和毫秒数。以 500 ms 划分级别，逐条写 JSON 日志。

// #[macro_export] 把宏放在库的根路径。use 让下面可以直接写 event!(…)。
use logmacro::event;
use std::io::{self, BufRead, Write};

fn main() -> io::Result<()> {
    let mut out = io::stdout().lock();
    // BufRead 提供 lines，enumerate 给每个 io::Result<String> 配一个从 0 开始的序号。
    for (index, line) in io::stdin().lock().lines().enumerate() {
        let line = line?;
        // split_whitespace 惰性地借出非空白片段，path 和 ms 最初都是本行的 &str。
        let mut parts = line.split_whitespace();
        // 闭包只借用 index，需要报错时才格式化行号。两个出错分支共用它。
        let bad = || {
            io::Error::new(
                io::ErrorKind::InvalidData,
                format!("第 {} 行需要路径和毫秒数", index + 1),
            )
        };
        // 三次 next 配合元组模式要求恰好两个片段。少一个或多一个都进入 else。
        let (Some(path), Some(ms), None) = (parts.next(), parts.next(), parts.next()) else {
            return Err(bad());
        };
        // 新绑定 ms 遮蔽原来的切片。map_err 忽略具体 ParseIntError，改报本行的 IO 错误。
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
