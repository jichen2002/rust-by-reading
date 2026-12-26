//! 确认实际链接 C 的命令能够往返，并将状态码翻译为命令行错误。

use std::io::Write;
use std::process::{Command, Output, Stdio};

fn run(input: &[u8]) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_rust-ffi"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(input).unwrap();
    child.wait_with_output().unwrap()
}

#[test]
fn example_matches() {
    let r = run(include_bytes!("../fixtures/mixed.txt"));
    assert!(r.status.success() && r.stderr.is_empty());
    assert_eq!(r.stdout, b"lines=2 scalars=11 bytes=15\n");
}

#[test]
fn bad_utf8_travels_back_through_c() {
    let r = run(b"ok\n\xff");
    assert!(!r.status.success() && r.stdout.is_empty());
    assert!(String::from_utf8(r.stderr).unwrap().contains("UTF-8"));
}
