//! 从真实可执行文件检查退出状态、输出字节、诊断去向和参数个数。

use std::process::Command;

// Cargo 为集成测试提供可执行文件的路径，env! 在编译时读取。每次都返回没有附加参数的新命令。
fn cli() -> Command {
    Command::new(env!("CARGO_BIN_EXE_treefs"))
}

#[test]
fn example_matches_exactly() {
    // 子进程继承测试的工作目录（包根目录）。output 成功收集到结果后，还要核对退出状态和输出。
    let out = cli().arg("fixtures/session.txt").output().unwrap();
    assert!(out.status.success());
    // include_bytes! 在编译时按本源文件的位置找样本。按字节比较，连空行和末尾换行也会检查。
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
            .contains("第 3 行，notes 不是文件")
    );
}

#[test]
fn rejects_missing_extra_and_unreadable_paths() {
    // 外层是三个 Vec<&str> 组成的数组。各向量长度可不同，args 会把其中的每一项作为独立参数。
    for args in [vec![], vec!["one", "two"], vec!["fixtures/missing.txt"]] {
        let out = cli().args(args).output().unwrap();
        assert!(!out.status.success());
        assert!(out.stdout.is_empty());
        assert!(!out.stderr.is_empty());
    }
}
