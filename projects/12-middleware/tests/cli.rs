//! 走真实标准输入，核对两种分发方式的输出和错误边界。
use std::io::Write;
use std::process::{Command, Output, Stdio};

fn run(mode: &str, data: &[u8]) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_middleware"))
        .arg(mode)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(data).unwrap();
    child.wait_with_output().unwrap()
}

#[test]
fn same_contract_through_both_dispatch_paths() {
    for mode in ["static", "dynamic"] {
        let out = run(mode, include_bytes!("../fixtures/paths.txt"));
        assert!(out.status.success());
        assert_eq!(out.stdout, "404\n200 青山\n200 blue\n429\n".as_bytes());
        assert!(out.stderr.is_empty());
    }
}

#[test]
fn malformed_input_keeps_earlier_output() {
    let out = run("dynamic", b"/api/ok\n\xff");
    assert!(!out.status.success());
    assert_eq!(out.stdout, b"200 ok\n");
    assert!(!out.stderr.is_empty());
    assert!(!run("other", b"").status.success());
}
