//! 从真实可执行文件检查退出状态、输出字节、诊断去向和参数个数。

use std::process::Command;

fn cli() -> Command {
    Command::new(env!("CARGO_BIN_EXE_object-pool"))
}

#[test]
fn example_matches_exactly() {
    // 子进程按运行目录打开输入，include_bytes! 从测试源码所在目录读入预期字节。
    // 比较整段输出也会核对重复键的顺序、空值和行尾换行。
    let out = cli().arg("fixtures/params.txt").output().unwrap();
    assert!(out.status.success());
    assert_eq!(out.stdout, include_bytes!("../fixtures/output.txt"));
    assert!(out.stderr.is_empty());
}

#[test]
fn bad_input_produces_no_partial_report() {
    // 第二行失败时，第一行已编码但尚未写出。分别验证退出状态、空输出和行号。
    let out = cli().arg("fixtures/bad.txt").output().unwrap();
    assert!(!out.status.success());
    assert!(out.stdout.is_empty());
    assert!(
        String::from_utf8(out.stderr)
            .unwrap()
            .contains("第 2 行，缺少等号")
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
