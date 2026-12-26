//! 一个按行编辑的草稿。add 移入字符串，undo 取回它，最后只借用剩下的内容。

use mini_vec::MiniVec;
use std::io::{self, BufRead, Write};

fn main() -> io::Result<()> {
    // 编译器根据下方 push 收到的 String 推断出 MiniVec<String>，即使输入为空也一样。
    let mut draft = MiniVec::new();
    for (index, line) in io::stdin().lock().lines().enumerate() {
        // BufRead::lines 逐行给出 io::Result<String>。读取或 UTF-8 解码失败时 ? 离开 main。
        let line = line?;
        let invalid = || {
            io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("第 {} 行指令无效或无法撤销", index + 1),
            )
        };
        // strip_prefix 匹配含尾随空格的前缀。成功时取出的 text 是剩余部分的 &str，
        // 即使剩下的是空串也会匹配 Some。缺少前缀才会转到下一项判断。
        if let Some(text) = line.strip_prefix("add ") {
            // 行缓冲稍后会释放。保留正文的所有权，扩容时无需再次克隆字符串。
            draft.push(text.to_owned());
        } else if line == "undo" {
            // 把闭包本身交给 ok_or_else，pop 返回 None 才调用它生成带行号的错误。
            // 成功时 ? 取出被撤销的 String，语句结束时释放它。
            draft.pop().ok_or_else(invalid)?;
        } else {
            return Err(invalid());
        }
    }
    let mut out = io::stdout().lock();
    // 遍历 &[String] 借出 &String。Write 让 writeln! 能向锁定的标准输出写入字节。
    for line in draft.as_slice() {
        writeln!(out, "{line}")?;
    }
    Ok(())
}
