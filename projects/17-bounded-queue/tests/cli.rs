//! 通过同一批采样验证队列容量不影响统计语义。

use std::fs::File;
use std::process::{Command, Output};

fn run(capacity: &str, path: &str) -> Output {
    // arg 传入容量，stdin 接管打开的文件。output 等子进程退出，再分别收集输出和诊断。
    Command::new(env!("CARGO_BIN_EXE_bounded-queue"))
        .arg(capacity)
        .stdin(File::open(path).unwrap())
        .output()
        .unwrap()
}

#[test]
fn peaks_do_not_depend_on_capacity() {
    // 一个槽可能触发等待，十个槽足以容纳全部输入。两次都应按服务名输出相同的峰值。
    for capacity in ["1", "10"] {
        let output = run(capacity, "fixtures/latency.txt");
        assert!(output.status.success());
        assert_eq!(output.stdout, b"api 312\ndb 80\nweb 40\n");
        assert!(output.stderr.is_empty());
    }
}

#[test]
fn invalid_input_still_closes_the_queue_without_printing_a_partial_report() {
    let output = run("1", "fixtures/invalid.txt");
    assert!(!output.status.success());
    assert!(output.stdout.is_empty());
    assert!(
        String::from_utf8(output.stderr)
            .unwrap()
            .contains("第 2 行")
    );
    // CLI 在调用 new 之前拒绝零容量。库测试则直接调用 new，检查它的 panic 约定。
    assert!(!run("0", "fixtures/latency.txt").status.success());
}
