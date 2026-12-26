//! 一个按行编辑的草稿。add 移入字符串，undo 取回它，最后只借用剩下的内容。

use mini_vec::MiniVec;
use std::io::{self, BufRead, Write};

fn main() -> io::Result<()> {
    let mut draft = MiniVec::new();
    for (index, line) in io::stdin().lock().lines().enumerate() {
        let line = line?;
        let invalid = || {
            io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("第 {} 行指令无效或无法撤销", index + 1),
            )
        };
        if let Some(text) = line.strip_prefix("add ") {
            // 行缓冲稍后会释放。保留正文的所有权，扩容时无需再次克隆字符串。
            draft.push(text.to_owned());
        } else if line == "undo" {
            // ? 先取出被撤销的 String，语句结束时释放它。
            draft.pop().ok_or_else(invalid)?;
        } else {
            return Err(invalid());
        }
    }
    let mut out = io::stdout().lock();
    for line in draft.as_slice() {
        writeln!(out, "{line}")?;
    }
    Ok(())
}
