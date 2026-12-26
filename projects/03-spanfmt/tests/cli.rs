//! 表格的两列是命令行输入和期望输出。库的边界另用具体的错误变体断言。

use spanfmt::{ParseSpanError, Span};
use std::process::Command;

#[test]
fn examples_show_only_nonzero_components() {
    for case in include_str!("../fixtures/cases.tsv").lines() {
        let (input, expected) = case.split_once('\t').unwrap();
        let output = Command::new(env!("CARGO_BIN_EXE_spanfmt"))
            .arg(input)
            .output()
            .unwrap();
        assert!(output.status.success(), "{input}");
        assert_eq!(output.stdout, format!("{expected}\n").as_bytes());
        assert!(output.stderr.is_empty());
    }
}

#[test]
fn neither_parsing_nor_multiplication_can_wrap() {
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
        let raw = format!("1{suffix}");
        assert_eq!(
            raw.parse::<Span>(),
            Err(ParseSpanError::UnknownUnit(suffix.into()))
        );
    }
}

#[test]
fn errors_go_to_stderr() {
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
