//! 核对输入顺序、父子路径和字节数。单独检查非法输入不会输出半份追踪。
use std::io::Write;
use std::process::{Command, Output, Stdio};

fn run(data: &[u8]) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_mini-tracing"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(data).unwrap();
    child.wait_with_output().unwrap()
}

#[test]
fn reports_are_grouped_by_request() {
    let out = run(include_bytes!("../fixtures/requests.txt"));
    assert!(out.status.success() && out.stderr.is_empty());
    assert_eq!(out.stdout, b"http-1/handle begin\nhttp-1/handle/measure bytes=6\nhttp-1/handle end\nhttp-2/handle begin\nhttp-2/handle/measure bytes=8\nhttp-2/handle end\n");
}

#[test]
fn empty_and_invalid_bodies() {
    // 一个 CRLF 代表一行空文本，仍然提交一个请求。0xff 则让整批在提交前解码失败。
    let empty = run(b"\r\n");
    assert!(String::from_utf8_lossy(&empty.stdout).contains("bytes=0\n"));
    let out = run(b"before\n\xff");
    assert!(!out.status.success() && out.stdout.is_empty() && !out.stderr.is_empty());
}
