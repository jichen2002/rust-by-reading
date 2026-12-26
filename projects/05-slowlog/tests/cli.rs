//! 从 shell 能观察到的三个量分别检查查询结果、错误诊断和退出码。

use std::process::{Command, Output};

fn run(args: &[&str]) -> Output {
    // env! 在编译时取到程序路径与包目录。current_dir 设置子进程工作目录，
    // 让它按本包的位置解析 fixtures 下的路径，父进程的工作目录不变。
    Command::new(env!("CARGO_BIN_EXE_slowlog"))
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .args(args)
        .output()
        .expect("启动 slowlog")
}

#[test]
fn route_is_filtered_before_the_last_maximum_is_selected() {
    for (route, expected) in [
        ("/login", r#"{"id":"d4","route":"/login","elapsed_ms":312}"#),
        (
            "/search",
            r#"{"id":"b2","route":"/search","elapsed_ms":870}"#,
        ),
        ("/pay", "null"),
    ] {
        let output = run(&["query", "fixtures/access.ndjson", "--route", route]);
        // code() 返回 Option<i32>。正常退出才有这里要比较的退出码，例如被信号终止时可能为 None。
        assert_eq!(output.status.code(), Some(0));
        assert_eq!(output.stdout, format!("{expected}\n").as_bytes());
        assert!(output.stderr.is_empty());
    }
}

#[test]
fn invalid_record_on_another_route_also_invalidates_the_query() {
    let output = run(&["query", "fixtures/invalid.ndjson", "--route", "/login"]);
    assert_eq!(output.status.code(), Some(1));
    assert!(output.stdout.is_empty());
    // 取走 stderr 的 Vec<u8>，验证 UTF-8 后得到 String。只比较稳定前缀，避免依赖解析库的措辞。
    let message = String::from_utf8(output.stderr).unwrap();
    assert!(message.starts_with("slowlog: fixtures/invalid.ndjson:2: 解析失败: "));
}

#[test]
fn opening_fails_before_any_line_exists() {
    let output = run(&["query", "fixtures/missing.ndjson", "--route", "/login"]);
    assert_eq!(output.status.code(), Some(1));
    assert!(output.stdout.is_empty());
    assert!(
        String::from_utf8(output.stderr)
            .unwrap()
            .contains("fixtures/missing.ndjson: 打开失败")
    );
}

#[test]
fn missing_route_is_a_usage_error_even_when_the_file_is_missing() {
    let output = run(&["query", "fixtures/missing.ndjson"]);
    assert_eq!(output.status.code(), Some(2));
    assert!(output.stdout.is_empty());
    assert!(
        String::from_utf8(output.stderr)
            .unwrap()
            .contains("--route")
    );
}
