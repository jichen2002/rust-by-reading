//! 不依赖具体线程调度次序，输出严格按批次顺序核对。

use std::fs::File;
use std::process::{Command, Output};

fn run(path: &str) -> Output {
    // Cargo 从包目录运行集成测试。stdin 接管打开的 File，转为子进程标准输入，
    // output 等待子进程退出并收集退出状态、标准输出和标准错误。
    Command::new(env!("CARGO_BIN_EXE_mini-runtime"))
        .stdin(File::open(path).unwrap())
        .output()
        .unwrap()
}

#[test]
fn batches_are_printed_in_submission_order() {
    let output = run("fixtures/batches.txt");
    assert!(output.status.success());
    assert_eq!(output.stdout, b"api 496\ndb 135\nweb 40\n");
    assert!(output.stderr.is_empty());
}

#[test]
fn malformed_batch_cancels_remaining_work() {
    // 只能从这里断言程序没有写出结果。前面已提交的任务有可能早已完成。
    let output = run("fixtures/invalid.txt");
    assert!(!output.status.success());
    assert!(output.stdout.is_empty());
    assert!(
        String::from_utf8(output.stderr)
            .unwrap()
            .contains("第 2 行")
    );
}
