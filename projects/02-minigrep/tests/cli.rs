//! 通过真实的 minigrep 进程核对三种写法。即使三者输出相同，
//! 也要分别和预期文本比较，避免三个实现恰好犯同一个错误。

use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;

const LOG: &str = "fixtures/requests.txt";

fn minigrep() -> Command {
    Command::new(env!("CARGO_BIN_EXE_minigrep"))
}

fn check(query: &str, path: &Path, expected: &str) {
    // None 表示不传第三个参数，单独检查默认入口。
    for mode in [None, Some("loop"), Some("iter"), Some("lazy")] {
        let mut cmd = minigrep();
        cmd.arg(query).arg(path);
        if let Some(name) = mode {
            cmd.arg(name);
        }
        let output = cmd.output().expect("无法启动 minigrep");
        assert!(output.status.success(), "{cmd:?} {output:?}");
        assert!(output.stderr.is_empty(), "{cmd:?} {output:?}");
        assert_eq!(output.stdout, expected.as_bytes(), "{cmd:?}");
    }
}

fn check_error(cmd: &mut Command) {
    let output = cmd.output().expect("无法启动 minigrep");
    assert!(!output.status.success(), "{cmd:?}");
    assert!(output.stdout.is_empty(), "{cmd:?}");
    // 文件系统的错误措辞因平台而异，只要求诊断写到标准错误流。
    assert!(!output.stderr.is_empty(), "{cmd:?}");
}

#[test]
fn matches_whole_lines_in_input_order() {
    check(
        "ERROR",
        Path::new(LOG),
        "ERROR 登录超时\nERROR storage full\n",
    );
    check("超时", Path::new(LOG), "ERROR 登录超时\n");
}

#[test]
fn no_match_is_successful_and_case_sensitive() {
    check("error", Path::new(LOG), "");
}

#[test]
fn literal_match_keeps_duplicates_and_normalizes_line_endings() {
    // 点号是普通字符。一行命中两次也只输出一次，重复的行则分别保留。
    let sample = Sample::new("literal", b"a.b a.b\r\naxb\r\na.b a.b");
    check("a.b", &sample.0, "a.b a.b\na.b a.b\n");
}

#[test]
fn empty_query_matches_even_blank_lines_but_not_an_extra_line_at_eof() {
    let sample = Sample::new("blank", b"first\r\n\r\nlast\n");
    check("", &sample.0, "first\n\nlast\n");
}

#[test]
fn empty_file_has_no_lines() {
    let sample = Sample::new("empty", b"");
    check("", &sample.0, "");
}

#[test]
fn rejects_missing_or_extra_arguments_and_unknown_modes() {
    check_error(&mut minigrep());
    check_error(minigrep().arg("ERROR"));
    check_error(minigrep().args(["ERROR", LOG, "unknown"]));
    check_error(minigrep().args(["ERROR", LOG, "loop", "extra"]));
}

#[test]
fn reports_file_errors_without_partial_matches() {
    // LOG 是普通文件，在它下面找子文件一定会失败。
    check_error(minigrep().arg("ERROR").arg(Path::new(LOG).join("missing")));
    let sample = Sample::new("invalid", b"ERROR first\n\xff");
    check_error(minigrep().arg("ERROR").arg(&sample.0));
}

/// 磁盘样本精确保留 CRLF、末尾缺失的换行和非法字节。
struct Sample(PathBuf);

impl Sample {
    fn new(name: &str, bytes: &[u8]) -> Self {
        let path = std::env::temp_dir().join(format!("minigrep-{}-{name}.txt", std::process::id()));
        // 独占创建成功后才构造 Sample，避免覆盖或清理已有文件。
        let mut file = File::create_new(&path).expect("无法创建临时样本");
        let sample = Self(path);
        file.write_all(bytes).expect("无法写入临时样本");
        sample
    }
}

impl Drop for Sample {
    fn drop(&mut self) {
        // 测试断言失败时也会离开作用域，只清理本用例创建的文件。
        let _ = fs::remove_file(&self.0);
    }
}
