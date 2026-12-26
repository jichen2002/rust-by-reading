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
    // take 从 Option<ChildStdin> 移出管道写端，原处留下 None。
    // write_all 借用临时句柄，语句结束时句柄关闭，子进程的 read_to_end 才能读到 EOF。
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
    // 字节串允许直接写入 0xff。输入管道传递原始字节，只把子进程的诊断解码成 String。
    let r = run(b"ok\n\xff");
    assert!(!r.status.success() && r.stdout.is_empty());
    assert!(String::from_utf8(r.stderr).unwrap().contains("UTF-8"));
}
