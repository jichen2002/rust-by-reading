//! 模拟路由缓存。容量来自命令行，每条标准输入命令产生一行结果。

use lru_cache::LruCache;
use std::io::{self, BufRead, Write};
use std::num::NonZeroUsize;

fn invalid(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, message)
}

fn main() -> io::Result<()> {
    let mut args = std::env::args_os().skip(1);
    // args_os 保留操作系统的原始参数。元组里先取容量，再检查末尾确实没有多余参数。
    let (Some(raw), None) = (args.next(), args.next()) else {
        return Err(invalid("用法：lru-cache <正整数容量>"));
    };
    // raw 是 OsString。to_str 借出 Option<&str>，and_then 只在 Some 时尝试解析。
    // NonZeroUsize 排除零。Result::ok 把解析错误丢弃，和无法解码统一成 None。
    // ok_or_else 在 None 时才构造 IO 错误，? 取出的 capacity 已经保证大于零。
    let capacity = raw
        .to_str()
        .and_then(|s| s.parse::<NonZeroUsize>().ok())
        .ok_or_else(|| invalid("容量必须是正整数"))?;
    let mut cache = LruCache::<String, String>::new(capacity);
    let mut out = io::stdout().lock();

    // BufRead::lines 逐行返回 io::Result<String>，enumerate 再配上从零开始的下标。
    // 读取失败由 ? 原样向上传播。这里保留了 IO 错误，和前面主动合并容量错误的选择不同。
    for (index, line) in io::stdin().lock().lines().enumerate() {
        let line = line?;
        let mut fields = line.split_whitespace();
        // 先连续取四次，分别是命令、键、可选值和用来发现多余字段的第四项。
        // 末尾的 None 要求没有多余字段。这里拿到的 key 和 value 都借自当前行。
        match (fields.next(), fields.next(), fields.next(), fields.next()) {
            (Some("PUT"), Some(key), Some(value), None) => {
                // 跨行保存的数据必须独立于 line，因此只在写入时创建 String。
                match cache.put(key.to_owned(), value.to_owned()) {
                    Some((old, _)) => writeln!(out, "EVICT {old}")?,
                    None => writeln!(out, "OK")?,
                }
            }
            (Some("GET"), Some(key), None, None) => {
                // 这里 Q = str。传入现成的 &str 即可，不需要再分配一个查询字符串。
                match cache.get(key) {
                    Some(value) => writeln!(out, "HIT {value}")?,
                    None => writeln!(out, "MISS")?,
                }
            }
            _ => {
                return Err(invalid(&format!(
                    "第 {} 行需要 GET 键 或 PUT 键 值",
                    index + 1
                )));
            }
        }
    }
    out.flush()
}
