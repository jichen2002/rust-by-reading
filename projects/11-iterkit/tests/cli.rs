//! 通过同一份含坏行的文件，区分“没有请求这行”和“跳过了错误”。

use std::process::{Command, Output};

fn run(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_iterkit"))
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .args(args)
        .output()
        .unwrap()
}

#[test]
fn reset_is_visible_and_changes_the_baseline() {
    let output = run(&["fixtures/bytes.txt"]);
    assert!(output.status.success());
    assert!(output.stderr.is_empty());
    assert_eq!(output.stdout, b"60 ok\n0 ok\n12 reset\n25 ok\n");
}

#[test]
fn limit_controls_when_bad_input_is_observed() {
    let short = run(&["fixtures/bad.txt", "1"]);
    assert!(short.status.success());
    assert_eq!(short.stdout, b"60 ok\n");
    let full = run(&["fixtures/bad.txt"]);
    assert!(!full.status.success());
    assert_eq!(full.stdout, short.stdout);
    assert!(String::from_utf8(full.stderr).unwrap().contains("第 3 行"));
    let empty = run(&["fixtures/bad.txt", "0"]);
    assert!(empty.status.success());
    assert!(empty.stdout.is_empty());
    assert!(!run(&["fixtures/bytes.txt", "-1"]).status.success());
}
