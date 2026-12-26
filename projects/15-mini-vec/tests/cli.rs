//! 通过管道验证所有编辑完成后才输出文本。

use std::fs::File;
use std::process::{Command, Output};

fn run(name: &str) -> Output {
    Command::new(env!("CARGO_BIN_EXE_mini-vec"))
        .stdin(File::open(name).unwrap())
        .output()
        .unwrap()
}

#[test]
fn undo_then_append_reuses_the_last_slot() {
    let result = run("fixtures/draft.txt");
    assert!(result.status.success());
    assert_eq!(result.stdout, "标题\n正文\n".as_bytes());
    assert!(result.stderr.is_empty());
}

#[test]
fn undo_cannot_remove_a_nonexistent_line() {
    let result = run("fixtures/invalid.txt");
    assert!(!result.status.success());
    assert!(result.stdout.is_empty());
    assert!(
        String::from_utf8(result.stderr)
            .unwrap()
            .contains("第 3 行")
    );
}
