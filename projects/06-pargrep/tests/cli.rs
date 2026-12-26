//! 在包目录中执行真正的二进制文件，分别检查两个输出流和退出状态。

use std::process::{Command, Output};

fn run(args: &[&str]) -> Output {
    // Cargo 在编译集成测试时提供二进制路径和包目录，运行位置不依赖启动测试的 shell。
    Command::new(env!("CARGO_BIN_EXE_pargrep"))
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .args(args)
        .output()
        .expect("无法启动 pargrep")
}

#[test]
fn changing_worker_count_does_not_change_order_or_remove_repeated_paths() {
    for size in ["1", "2", "4"] {
        let output = run(&[
            size,
            "ERROR",
            "fixtures/db.txt",
            "fixtures/api.txt",
            "fixtures/db.txt",
        ]);
        assert!(output.status.success());
        assert!(output.stderr.is_empty());
        assert_eq!(
            String::from_utf8(output.stdout).unwrap(),
            // concat! 在编译期把多段字面量接成一个 &str，换行符由每一段显式给出。
            concat!(
                "fixtures/db.txt:1:ERROR connection refused\n",
                "fixtures/api.txt:2:ERROR 登录超时\n",
                "fixtures/api.txt:4:ERROR storage full\n",
                "fixtures/db.txt:1:ERROR connection refused\n",
            )
        );
    }
}

#[test]
fn a_bad_file_does_not_hide_later_matches() {
    let output = run(&["1", "ERROR", "fixtures/missing.txt", "fixtures/db.txt"]);
    assert!(!output.status.success());
    // 系统的 IO 错误文字因平台而异。固定能定位文件的前缀。
    let err = String::from_utf8(output.stderr).unwrap();
    assert!(err.starts_with("pargrep: fixtures/missing.txt: "));
    assert_eq!(
        output.stdout,
        b"fixtures/db.txt:1:ERROR connection refused\n"
    );
}

#[test]
fn no_matches_is_success_and_queries_are_literal() {
    for query in ["error", ".", "E.*R"] {
        let output = run(&["2", query, "fixtures/api.txt", "fixtures/db.txt"]);
        assert!(output.status.success());
        assert!(output.stdout.is_empty());
        assert!(output.stderr.is_empty());
    }
}

#[test]
fn empty_query_keeps_every_line_and_unicode_matches_use_original_line_numbers() {
    let empty = run(&["1", "", "fixtures/db.txt"]);
    assert!(empty.status.success());
    assert_eq!(
        empty.stdout,
        b"fixtures/db.txt:1:ERROR connection refused\nfixtures/db.txt:2:INFO reconnected\n"
    );
    let unicode = run(&["2", "登录", "fixtures/api.txt"]);
    assert!(unicode.status.success());
    assert_eq!(
        unicode.stdout,
        "fixtures/api.txt:2:ERROR 登录超时\n".as_bytes()
    );
}

#[test]
fn reject_bad_arguments_before_searching() {
    for args in [
        // 第一项用 [..] 借成切片。各组参数长度不同，都可以传成同一个类型 &[&str]。
        &[][..],
        &["2", "ERROR"],
        &["0", "ERROR", "fixtures/api.txt"],
        &["65", "ERROR", "fixtures/api.txt"],
        &["two", "ERROR", "fixtures/api.txt"],
    ] {
        let output = run(args);
        assert!(!output.status.success());
        assert!(output.stdout.is_empty());
        assert!(String::from_utf8(output.stderr).unwrap().contains("线程数"));
    }
}
