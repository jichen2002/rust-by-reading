//! 集成测试从独立 crate 调用宏，同时验证宏路径、求值、错误和进程输出。

use logmacro::event;
use std::io::Write;
use std::process::{Command, Stdio};

#[test]
fn empty_fields_and_optional_comma() {
    let mut out = Vec::new();
    event!(&mut out, Info, "start").unwrap();
    event!(&mut out, Info, "stop",).unwrap();
    assert_eq!(out, b"[\"INFO\",\"start\",[]]\n[\"INFO\",\"stop\",[]]\n");
}

#[test]
fn expands_to_the_same_call_and_evaluates_each_field_once() {
    // 故意占用和库内同名的名字，验证 $crate 路径不会被调用者遮蔽。
    let emit = String::from("a\"b\n");
    let mut calls = 0;
    let mut next = || {
        calls += 1;
        calls
    };
    let mut out = Vec::new();
    event!(
        &mut out,
        Warn,
        "收到\n事件",
        tag = emit,
        n = next(),
        n = next(),
    )
    .unwrap();
    assert_eq!(calls, 2);
    let mut direct = Vec::new();
    logmacro::emit(
        &mut direct,
        logmacro::Level::Warn,
        "收到\n事件",
        &[("tag", &emit), ("n", &1), ("n", &2)],
    )
    .unwrap();
    assert_eq!(out, direct);
    assert_eq!(out.iter().filter(|&&c| c == b'\n').count(), 1);
}

#[test]
fn writer_failure_is_returned() {
    let mut sink = &mut [0_u8; 2][..];
    assert!(event!(&mut sink, Info, "too long").is_err());
}

#[test]
fn real_cli_checks_threshold_and_rejects_bad_input() {
    for (input, success) in [
        (include_str!("../fixtures/access.txt"), true),
        (include_str!("../fixtures/invalid.txt"), false),
    ] {
        let mut child = Command::new(env!("CARGO_BIN_EXE_logmacro"))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        child
            .stdin
            .take()
            .unwrap()
            .write_all(input.as_bytes())
            .unwrap();
        let output = child.wait_with_output().unwrap();
        assert_eq!(output.status.success(), success);
        if success {
            assert_eq!(
                String::from_utf8(output.stdout).unwrap(),
                concat!(
                    "[\"INFO\",\"请求\",[[\"route\",\"/login\"],[\"elapsed_ms\",\"24\"]]]\n",
                    "[\"WARN\",\"慢请求\",[[\"route\",\"/search\"],[\"elapsed_ms\",\"500\"]]]\n"
                )
            );
            assert!(output.stderr.is_empty());
        } else {
            assert!(output.stdout.is_empty());
            assert!(
                String::from_utf8(output.stderr)
                    .unwrap()
                    .contains("第 1 行")
            );
        }
    }
}
