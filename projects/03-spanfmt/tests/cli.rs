//! 表格的两列是命令行输入和期望输出。库的边界另用具体的错误变体断言。

use spanfmt::{ParseSpanError, Span};
use std::process::Command;

#[test]
fn examples_show_only_nonzero_components() {
    for case in include_str!("../fixtures/cases.tsv").lines() {
        // '\t' 是一个制表字符。split_once 借出首个分隔符两侧的 &str，缺列会得到 None。
        // unwrap 让损坏的测试表直接报错，避免把坏样本当成待验证的程序行为。
        let (input, expected) = case.split_once('\t').unwrap();
        let output = Command::new(env!("CARGO_BIN_EXE_spanfmt"))
            .arg(input)
            .output()
            .unwrap();
        assert!(output.status.success(), "{input}");
        // format! 生成含换行的 String，as_bytes 临时借出字节，与捕获的 Vec<u8> 比较。
        assert_eq!(output.stdout, format!("{expected}\n").as_bytes());
        assert!(output.stderr.is_empty());
    }
}

#[test]
fn neither_parsing_nor_multiplication_can_wrap() {
    // 左侧的类型沿着 unwrap 反推到 parse，这里省去了 ::<Span>。
    let largest: Span = "18446744073709551615ms".parse().unwrap();
    assert_eq!(largest.as_millis(), u64::MAX);
    for raw in [
        "18446744073709551616ms",
        "18446744073709552s",
        "307445734561826m",
    ] {
        assert_eq!(raw.parse::<Span>(), Err(ParseSpanError::Overflow));
    }
}

#[test]
fn errors_keep_the_unrecognized_suffix() {
    for raw in ["", "s", "-1s", "+1m", "三秒", " 9s"] {
        assert_eq!(raw.parse::<Span>(), Err(ParseSpanError::MissingNumber));
    }
    for suffix in ["", "秒", "h", ".5s", "m 30s", "s "] {
        // 构造错误时，UnknownUnit 要求 String，于是 suffix.into() 从 &str 复制出拥有的文本。
        let raw = format!("1{suffix}");
        assert_eq!(
            raw.parse::<Span>(),
            Err(ParseSpanError::UnknownUnit(suffix.into()))
        );
    }
}

#[test]
fn errors_go_to_stderr() {
    // 外层数组需要每一项类型相同。vec! 构造 Vec<&str>，各组参数个数却可以不同。
    for args in [
        vec![],
        vec!["1s", "2s"],
        vec!["-1s"],
        vec!["1h"],
        vec!["18446744073709551615m"],
    ] {
        let result = Command::new(env!("CARGO_BIN_EXE_spanfmt"))
            .args(args)
            .output()
            .unwrap();
        assert!(!result.status.success());
        assert!(result.stdout.is_empty());
        assert!(!result.stderr.is_empty());
    }
}
