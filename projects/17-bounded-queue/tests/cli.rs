//! 通过同一批采样验证队列容量不影响统计语义。

use std::fs::File;
use std::process::{Command, Output};

fn run(capacity: &str, path: &str) -> Output {
    Command::new(env!("CARGO_BIN_EXE_bounded-queue"))
        .arg(capacity)
        .stdin(File::open(path).unwrap())
        .output()
        .unwrap()
}

#[test]
fn peaks_do_not_depend_on_capacity() {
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
    assert!(!run("0", "fixtures/latency.txt").status.success());
}
