//! 逐行读取并检查文件。parse_line 只认识单条 JSON，read_rows 负责补充出错的位置。

// crate 从本次编译的根模块出发。query 与 input 同级，因此从根进入 query 找 Record。
use crate::query::Record;
use std::error::Error;
use std::fmt;
use std::fs::File;
use std::io::{self, BufRead, BufReader};
use std::path::{Path, PathBuf};

/// 打开失败时还没有行号。读取和解析都可能在某一行失败，保留各自的原始错误。
#[derive(Debug)]
// pub(super) 使父模块及其子模块可见。每个变体都有自己的具名字段。
pub(super) enum LoadError {
    Open {
        path: PathBuf,
        source: io::Error,
    },
    Read {
        path: PathBuf,
        line: usize,
        source: io::Error,
    },
    Parse {
        path: PathBuf,
        line: usize,
        source: serde_json::Error,
    },
}

impl fmt::Display for LoadError {
    /// 主程序用 {} 打印错误时调用这里。显示位置使用从 1 开始的文件行号。
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // 匹配 &LoadError 会借出字段。path.display() 生成用于显示的适配器，不消耗 PathBuf。
        match self {
            Self::Open { path, source } => write!(f, "{}: 打开失败: {source}", path.display()),
            Self::Read { path, line, source } => {
                write!(f, "{}:{line}: 读取失败: {source}", path.display())
            }
            Self::Parse { path, line, source } => {
                write!(f, "{}:{line}: 解析失败: {source}", path.display())
            }
        }
    }
}

impl Error for LoadError {
    /// source 把底层错误借给需要追溯原因的调用者。借用长度由 &self 决定。
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            // | 连接两个候选模式，.. 忽略其余字段。两边绑定的 source 都是 &io::Error。
            Self::Open { source, .. } | Self::Read { source, .. } => Some(source),
            Self::Parse { source, .. } => Some(source),
        }
    }
}

/// 每个物理行必须是一个 JSON 对象。缺字段、类型不符或 JSON 语法错误都会失败。
fn parse_line(line: &str) -> Result<Record, serde_json::Error> {
    // serde 的结构体派生还可能按位置接收数组。这里按日志约定先限制最外层形状。
    // trim_start 只借出跳过前导空白的切片。返回类型使 custom 构造 serde_json::Error。
    if !line.trim_start().starts_with('{') {
        return Err(serde::de::Error::custom("每行必须是一个 JSON 对象"));
    }
    // 函数的返回类型告诉编译器，from_str 要借助 Record 的 Deserialize 实现来解析。
    serde_json::from_str(line)
}

/// path 仅用于诊断。遇到第一条坏行就停止，不返回已成功解析的那部分记录。
fn read_rows(path: &Path, reader: impl BufRead) -> Result<Vec<Record>, LoadError> {
    // BufRead::lines 按值接收 reader，每次给出 io::Result<String>。enumerate 配上从零开始的下标。
    reader
        .lines()
        .enumerate()
        .map(|(index, result)| {
            let line = index + 1;
            // 第一个 map_err 只在读取失败时复制路径。这里的 ? 从本次闭包调用返回。
            let text = result.map_err(|source| LoadError::Read {
                path: path.to_owned(),
                line,
                source,
            })?;
            // 读取成功仍可能遇到无效 JSON。第二个 map_err 保留这次解析的失败原因。
            parse_line(&text).map_err(|source| LoadError::Parse {
                path: path.to_owned(),
                line,
                source,
            })
        })
        // 收集的是 Result<Vec<Record>, LoadError>。全成功才产生 Vec，首个 Err 会中止遍历。
        .collect()
}

/// 只打开一次文件。空文件成功返回空向量，读取或解析错误带有路径和行号。
pub(super) fn load(path: &Path) -> Result<Vec<Record>, LoadError> {
    let file = File::open(path).map_err(|source| LoadError::Open {
        path: path.to_owned(),
        source,
    })?;
    read_rows(path, BufReader::new(file))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_file_has_no_records_but_a_blank_line_is_an_error() {
        let path = Path::new("empty.ndjson");
        assert!(read_rows(path, &b""[..]).unwrap().is_empty());
        // matches! 用模式检查一个值，返回 bool。只要求解析错误发生在第 1 行，.. 略过其余字段。
        assert!(matches!(
            read_rows(path, &b"\n"[..]),
            Err(LoadError::Parse { line: 1, .. })
        ));
    }

    #[test]
    fn decoding_and_json_errors_preserve_their_kind_and_location() {
        let path = Path::new("test.ndjson");
        // 先送一条合法记录，然后送非法 UTF-8。lines 还未得到 String 就失败了。
        let data = b"{\"id\":\"a\",\"route\":\"/\",\"elapsed_ms\":9}\r\n\xff\n";
        let error = read_rows(path, &data[..]).unwrap_err();
        assert!(matches!(error, LoadError::Read { line: 2, .. }));
        assert!(error.source().is_some());
        assert!(error.to_string().starts_with("test.ndjson:2: 读取失败"));

        // 首个错误是坏 JSON。后面的解码错误不应覆盖它。
        let error = read_rows(path, &b"{}\n\xff\n"[..]).unwrap_err();
        assert!(matches!(error, LoadError::Parse { line: 1, .. }));
    }

    #[test]
    fn require_an_object_with_all_fields_and_unsigned_integer_milliseconds() {
        // r#"..."# 是原始字符串。内部双引号无须转义，直到遇到匹配的结束分隔符。
        for line in [
            "{",
            r#"["a","/",9]"#,
            r#"{"id":"a","route":"/"}"#,
            r#"{"id":"a","route":"/","elapsed_ms":-1}"#,
            r#"{"id":"a","route":"/","elapsed_ms":2.5}"#,
            r#"{"id":"a","route":"/","elapsed_ms":18446744073709551616}"#,
        ] {
            assert!(parse_line(line).is_err(), "错误接受了 {line}");
        }

        // 最大的 u64 是合法值。未知字段可以读入，但不会出现在输出中。
        let line = r#"{"id":"a","route":"/","elapsed_ms":18446744073709551615,"extra":1}"#;
        let record = parse_line(line).unwrap();
        assert_eq!(
            serde_json::to_string(&record).unwrap(),
            r#"{"id":"a","route":"/","elapsed_ms":18446744073709551615}"#
        );
    }
}
