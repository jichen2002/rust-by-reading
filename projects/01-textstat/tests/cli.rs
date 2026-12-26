//! 在真实进程边界检查输入、两条输出流和退出状态。
//! 这里用字节切片传入样本，才能构造无法用 &str 表达的非法 UTF-8。

use std::io::Write;
use std::process::{Command, Output, Stdio};

fn run(input: &[u8]) -> Output {
    // env! 在编译时读取 Cargo 提供的路径。三个 piped() 让测试可以输入字节并捕获输出。
    let mut child = Command::new(env!("CARGO_BIN_EXE_textstat"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("无法启动 textstat");

    // 写完立即关闭管道。若写端仍打开，程序会继续等待 EOF。
    {
        let mut stdin = child.stdin.take().expect("未创建标准输入管道");
        stdin.write_all(input).expect("写入样本失败");
    }
    child.wait_with_output().expect("等待 textstat 退出失败")
}

/// 核对一次成功执行。断言消息中的 :? 采用 Debug 格式，让换行等不可见字符也可辨认。
fn check(input: &str, expected: &str) {
    let output = run(input.as_bytes());
    assert!(output.status.success(), "{output:?}");
    assert!(output.stderr.is_empty(), "{output:?}");
    assert_eq!(output.stdout, expected.as_bytes(), "输入为 {input:?}");
}

#[test]
fn matches_the_readme_example() {
    // 直接引用文档配套的文件，包含 Hi 后面的换行符。
    check(include_str!("../fixtures/mixed.txt"), "2 3 15\n");
}

#[test]
fn empty_input_has_no_lines() {
    check("", "0 0 0\n");
}

#[test]
fn counts_an_unterminated_last_line() {
    check("Hi", "1 1 2\n");
}

#[test]
fn distinguishes_blank_lines_from_a_trailing_terminator() {
    check("\n", "1 0 1\n");
    check("a\n", "1 1 2\n");
    check("a\n\n", "2 1 3\n");
}

#[test]
fn crlf_is_one_line_ending_but_two_bytes() {
    check("a\r\nb\r\n", "2 2 6\n");
}

#[test]
fn lone_carriage_return_separates_words_but_not_lines() {
    check("a\rb", "1 2 3\n");
}

#[test]
fn splits_on_unicode_whitespace_and_skips_empty_words() {
    check("a\u{3000}b", "1 2 5\n");
    check(" \t  \n", "1 0 5\n");
    check("  a\t b  ", "1 2 8\n");
}

#[test]
fn preserves_punctuation_and_counts_utf8_bytes() {
    check("你好，世界", "1 1 15\n");
}

#[test]
fn rejects_invalid_utf8_without_printing_partial_counts() {
    let output = run(b"valid line\n\xff");
    assert!(!output.status.success());
    assert!(output.stdout.is_empty());
    // 不依赖特定平台或特定 Rust 版本的报错措辞。
    assert!(!output.stderr.is_empty());
}
