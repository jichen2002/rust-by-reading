//! 从真实可执行文件检查退出状态、输出字节、诊断去向和参数个数。

use std::process::Command;

fn cli() -> Command {
    Command::new(env!("CARGO_BIN_EXE_mini-service"))
}

#[test]
fn example_matches_exactly() {
    let out = cli().arg("fixtures/requests.txt").output().unwrap();
    assert!(out.status.success());
    // arg 给进程传的路径相对包目录。include_bytes! 则在编译时相对本测试文件读取样本，
    // 按字节比较还能发现制表符或末尾换行的差异。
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
            .contains("第 2 行，数量必须是")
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
