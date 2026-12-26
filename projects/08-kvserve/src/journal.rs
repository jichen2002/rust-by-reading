//! 每条变更追加一行，启动时按序重放。`Journal` 持有唯一的文件句柄，
//! 在 `Server::open` 中取得文件锁，再随 `Store` 一起移进存储线程。

use crate::store::{Change, CommitLog, Entries, MAX_KEY, MAX_VALUE};
use std::{
    fs::{File, OpenOptions},
    io::{self, BufRead, BufReader, Read, Seek, Write},
    path::Path,
};

// JSON 最坏时把一个控制字节写成六字节的 \u00xx。额外 128 字节容纳固定字段名、
// 序号、校验值和分隔符。损坏日志即使一直没有换行，读取也有上界。
const MAX_LINE: usize = (MAX_KEY + MAX_VALUE) * 6 + 128;

pub(crate) struct Journal {
    file: File,
    next: u64,
}

impl Journal {
    /// 先取得独占锁，再检查完整历史。失败时保留原文件，绝不自动修剪坏尾。
    pub fn open(path: &Path) -> io::Result<(Self, Entries)> {
        // OpenOptions 逐项设定打开方式，open 才访问路径。create(true) 允许新建，已有内容会保留。
        let mut file = OpenOptions::new()
            .read(true)
            .append(true)
            .create(true)
            .open(path)?;
        if !file.metadata()?.is_file() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "日志必须是普通文件",
            ));
        }
        // try_lock 遇到占用立即报错。File 离开作用域时自动释放锁。
        file.try_lock()?;
        // Seek::rewind 把读位置移回开头。BufReader 暂借文件做重放，之后 Journal 仍接管原句柄。
        file.rewind()?;
        let (next, entries) = replay(BufReader::new(&file))?;
        // 前次进程可能在写完完整记录后、同步返回前退出。先确认可同步，再对外服务。
        file.sync_all()?;
        Ok((Self { file, next }, entries))
    }
}

impl CommitLog for Journal {
    /// 收到 Ok(()) 后才可以修改内存表。出错时磁盘上可能已经有部分或全部字节。
    fn commit(&mut self, change: &Change) -> io::Result<()> {
        // JSON 会转义字符串中的制表符和换行，所以一行恰好对应一条记录。
        let json = serde_json::to_string(change)?;
        // hash 接收 &[u8] 并返回 u32。:08x 用小写十六进制表示，左侧补零到 8 位。
        let crc = crc32fast::hash(json.as_bytes());
        let line = format!("{}\t{crc:08x}\t{json}\n", self.next);
        self.file.write_all(line.as_bytes())?;
        self.file.sync_all()?;
        self.next += 1;
        Ok(())
    }
}

/// BufRead 让重放既能读文件缓冲区，也能在测试里直接读 &[u8]。
fn replay(mut reader: impl BufRead) -> io::Result<(u64, Entries)> {
    let mut entries = Entries::new();
    let mut next = 1;
    let mut line = Vec::new();
    loop {
        line.clear();
        // take 按值接收 self，因此传入一次短暂的可变借用，保留 reader 给下一轮。
        // 多读一个字节，区分恰好到上限与超长。0 表示上一行之后没有任何字节。
        let mut limited = (&mut reader).take(MAX_LINE as u64 + 1);
        // BufRead::read_until 读到分隔字节或输入结束，连同遇到的换行一起追加到 Vec<u8>，返回新增字节数。
        if limited.read_until(b'\n', &mut line)? == 0 {
            return Ok((next, entries));
        }
        // and_then 只在解码成功后调用闭包，两个步骤都返回 Result。
        let applied = decode(&line, next).and_then(|change| change.apply(&mut entries));
        applied.map_err(|error| invalid(format!("日志第 {next} 行无效，{error}")))?;
        next += 1;
    }
}

/// 先检查边界、序号和原始 JSON 字节，再交给 serde 构造有类型的变更。
fn decode(line: &[u8], expected: u64) -> io::Result<Change> {
    if line.len() > MAX_LINE {
        return Err(invalid("记录过长"));
    }
    // 同名 let 遮蔽旧绑定。先借出合法的 &str，再借出不带换行的子串，两步都不复制正文。
    let line = str::from_utf8(line).map_err(|_| invalid("记录不是 UTF-8"))?;
    let line = line
        .strip_suffix('\n')
        .ok_or_else(|| invalid("记录缺少结尾换行"))?;
    // let ... else 只在模式匹配成功时继续，后续可以直接使用拆出的三个 &str。
    let Some((seq, rest)) = line.split_once('\t') else {
        return Err(invalid("缺少序号分隔符"));
    };
    let Some((crc, json)) = rest.split_once('\t') else {
        return Err(invalid("缺少校验值分隔符"));
    };
    if seq != expected.to_string() {
        return Err(invalid("序号不连续"));
    }
    if crc != format!("{:08x}", crc32fast::hash(json.as_bytes())) {
        return Err(invalid("CRC32 校验失败"));
    }
    serde_json::from_str(json).map_err(|error| invalid(format!("无法解析变更，{error}")))
}

// Into<String> 同时接受借用的字面量和 format! 已构造的 String，统一让错误拥有消息。
fn invalid(reason: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, reason.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn valid_checksum_does_not_replace_schema_and_state_checks() {
        // 用原始字符串保留 JSON 引号，再为每条坏记录计算正确的校验值，让测试走到下一层校验。
        for json in [
            r#"{"op":"put","key":"x"}"#,
            r#"{"op":"put","key":"/","value":"x"}"#,
            r#"{"op":"put","key":"x","value":"y","unknown":1}"#,
            r#"{"op":"delete","key":"missing"}"#,
        ] {
            let line = format!("1\t{:08x}\t{json}\n", crc32fast::hash(json.as_bytes()));
            assert_eq!(
                replay(line.as_bytes()).unwrap_err().kind(),
                io::ErrorKind::InvalidData
            );
        }
    }

    #[test]
    fn oversized_unterminated_record_has_a_bounded_read() {
        let data = vec![b'a'; MAX_LINE + 2];
        // rest 是 &[u8]。传入 &mut rest 后，读取会推进这个切片的起点，底层 Vec 的内容不变。
        let mut rest = data.as_slice();
        assert!(replay(&mut rest).is_err());
        assert_eq!(rest, b"a");
    }
}
