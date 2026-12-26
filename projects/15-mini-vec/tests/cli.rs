//! 把样例文件接到子进程的标准输入，检查程序是否等所有编辑完成后才输出文本。

use std::fs::File;
use std::process::{Command, Output};

fn run(name: &str) -> Output {
    // stdin 接收可转换成 Stdio 的值。把 File 按值交给它，子进程就可以直接从文件读入。
    // output() 等进程结束后，分别返回退出状态和两路输出字节。
    Command::new(env!("CARGO_BIN_EXE_mini-vec"))
        .stdin(File::open(name).unwrap())
        .output()
        .unwrap()
}

#[test]
fn undo_then_append_reuses_the_last_slot() {
    let result = run("fixtures/draft.txt");
    assert!(result.status.success());
    // 按字节比较，确保撤销的内容没有残留，最后一行也确实有换行符。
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
