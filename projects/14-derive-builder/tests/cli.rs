//! 从真实可执行文件检查退出状态、输出字节、诊断去向和参数个数。

use std::process::Command;

fn cli() -> Command {
    // Cargo 在编译集成测试时提供二进制路径。env! 中保留二进制名原有的连字符。
    Command::new(env!("CARGO_BIN_EXE_derive-builder"))
}

#[test]
fn example_matches_exactly() {
    // output() 等子进程结束并收集两路输出。unwrap 只确认进程操作成功，退出码要另查。
    let out = cli().arg("fixtures/jobs.txt").output().unwrap();
    assert!(out.status.success());
    // 运行时路径相对包目录。include_bytes! 则在编译时从本测试文件的目录定位样本。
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
    // 外层数组元素都是 Vec<&str>，每个向量的长度可以不同。args 按迭代顺序逐个传参。
    for args in [vec![], vec!["one", "two"], vec!["fixtures/missing.txt"]] {
        let out = cli().args(args).output().unwrap();
        assert!(!out.status.success());
        assert!(out.stdout.is_empty());
        assert!(!out.stderr.is_empty());
    }
}
