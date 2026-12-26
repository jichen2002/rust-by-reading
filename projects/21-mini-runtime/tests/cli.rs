//! 不依赖具体线程调度次序，输出严格按批次顺序核对。

use std::fs::File;
use std::process::{Command, Output};

fn run(path: &str) -> Output {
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
    let output = run("fixtures/invalid.txt");
    assert!(!output.status.success());
    assert!(output.stdout.is_empty());
    assert!(
        String::from_utf8(output.stderr)
            .unwrap()
            .contains("第 2 行")
    );
}
