//! 从真实可执行文件检查退出状态、输出字节、诊断去向和参数个数。

use std::process::Command;

fn cli() -> Command {
    Command::new(env!("CARGO_BIN_EXE_derive-builder"))
}

#[test]
fn example_matches_exactly() {
    let out = cli().arg("fixtures/jobs.txt").output().unwrap();
    assert!(out.status.success());
    assert_eq!(out.stdout, include_bytes!("../fixtures/output.txt"));
    assert!(out.stderr.is_empty());
}

#[test]
fn bad_input_produces_no_partial_report() {
    let out = cli().arg("fixtures/bad.txt").output().unwrap();
    assert!(!out.status.success());
    assert!(out.stdout.is_empty());
    assert!(
        String::from_utf8(out.stderr)
            .unwrap()
            .contains("第 2 行，缺少字段 body")
    );
}

#[test]
fn rejects_missing_extra_and_unreadable_paths() {
    for args in [vec![], vec!["one", "two"], vec!["fixtures/missing.txt"]] {
        let out = cli().args(args).output().unwrap();
        assert!(!out.status.success());
        assert!(out.stdout.is_empty());
        assert!(!out.stderr.is_empty());
    }
}
