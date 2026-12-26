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
    // 闭包可变借用 calls，属于 FnMut。调用需要 &mut self，因此 next 也绑定为 mut。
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
    // next 在宏展开后的调用中已用完，借用可以结束。即使字段同名，两次表达式也都求值。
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
    // iter 借出 &u8，filter 再借成 &&u8。模式 &&c 取出字节，与换行的字节值比较。
    // count 驱动遍历。消息里的换行已转义，应只数到 writeln! 追加的那一个。
    assert_eq!(out.iter().filter(|&&c| c == b'\n').count(), 1);
}

#[test]
fn writer_failure_is_returned() {
    // 取整个数组的可变切片。&mut [u8] 实现了 Write，写入只会消耗可用空间，
    // 不会扩容。再借用 sink 让 emit 能更新剩余切片，两个字节肯定写不完整条事件。
    let mut sink = &mut [0_u8; 2][..];
    assert!(event!(&mut sink, Info, "too long").is_err());
}

#[test]
fn real_cli_checks_threshold_and_rejects_bad_input() {
    // include_str! 在编译时读取 UTF-8 样本。成对列出输入和期望的进程成功状态。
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
                // concat! 在编译时将两条字符串字面量拼成一个 &str，包含两次行尾换行。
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
