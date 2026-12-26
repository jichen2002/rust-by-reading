//! 通过真实文件和管道验证两条输入路径的语义一致。

use std::io::Write;
use std::process::{Command, Output, Stdio};

fn run(args: &[&str], input: &[u8]) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_tail"))
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    // take 得到管道的所有权，这条语句结束后即关闭写端，使子进程能读到 EOF。
    child.stdin.take().unwrap().write_all(input).unwrap();
    child.wait_with_output().unwrap()
}

#[test]
fn file_and_pipe_agree() {
    for result in [
        run(&["2", "fixtures/events.txt"], b""),
        run(&["2"], include_bytes!("../fixtures/events.txt")),
    ] {
        assert!(result.status.success());
        assert_eq!(result.stdout, "08:03 写入日志\n08:04 关闭连接\n".as_bytes());
        assert!(result.stderr.is_empty());
    }
}

#[test]
fn handles_short_input_and_zero() {
    // 零行时子进程可以立即退出。用非空文件验证，不向可能已关闭的管道写数据。
    let zero = run(&["0", "fixtures/events.txt"], b"");
    assert!(zero.status.success());
    assert!(zero.stdout.is_empty() && zero.stderr.is_empty());

    for (n, input, expected) in [
        ("2", "", ""),
        ("5", "x\r\ny", "x\r\ny"),
        ("1", "x\n\n", "\n"),
    ] {
        let result = run(&[n], input.as_bytes());
        assert!(result.status.success());
        assert_eq!(result.stdout, expected.as_bytes());
        assert!(result.stderr.is_empty());
    }
}

#[test]
fn invalid_data_even_in_discarded_lines_fails_without_output() {
    let result = run(&["1"], b"before\n\xff\nlast\n");
    assert!(!result.status.success());
    assert!(result.stdout.is_empty());
    assert!(!result.stderr.is_empty());
}

#[test]
fn invalid_arguments_and_missing_file_fail() {
    for args in [
        vec![],
        vec![""],
        vec!["-1"],
        vec!["+2"],
        vec!["2", "a", "b"],
        vec!["0", "fixtures/missing"],
    ] {
        let result = run(&args, b"");
        assert!(!result.status.success());
        assert!(result.stdout.is_empty());
        assert!(!result.stderr.is_empty());
    }
}
