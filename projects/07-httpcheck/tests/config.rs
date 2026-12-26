//! 只校验文本。错误配置即使出现在最后一项，也不应走到网络阶段。

use std::process::Command;

use httpcheck::Config;
use serde_json::{Value, json};

const EXAMPLE: &str = include_str!("../fixtures/services.json");

#[test]
fn accepts_example_and_ipv6_loopback() {
    Config::parse(EXAMPLE).unwrap();
    let mut config: Value = serde_json::from_str(EXAMPLE).unwrap();
    config["services"][0]["url"] = json!("http://[::1]:8080/health");
    Config::parse(&config.to_string()).unwrap();
}

#[test]
fn rejects_zero_limits_empty_or_ambiguous_services() {
    for (field, value) in [
        ("concurrency", json!(0)),
        ("timeout_ms", json!(0)),
        ("timeout_ms", json!(-1)),
        ("services", json!([])),
        ("extra", json!(true)),
    ] {
        let mut config: Value = serde_json::from_str(EXAMPLE).unwrap();
        config[field] = value;
        assert!(Config::parse(&config.to_string()).is_err(), "{config}");
    }
    for name in ["", "ready", "two words", "row\nbreak"] {
        let mut config: Value = serde_json::from_str(EXAMPLE).unwrap();
        config["services"][2]["name"] = json!(name);
        assert!(Config::parse(&config.to_string()).is_err(), "{config}");
    }
}

#[test]
fn rejects_non_local_targets_and_unsupported_urls() {
    for url in [
        "http://127.0.0.1.example.org/",
        "http://127.0.0.1@example.org/",
        "https://127.0.0.1/",
        "http://user@127.0.0.1/",
        "http://127.0.0.1/#details",
        "/health",
    ] {
        let mut config: Value = serde_json::from_str(EXAMPLE).unwrap();
        config["services"][2]["url"] = json!(url);
        assert!(Config::parse(&config.to_string()).is_err(), "{url}");
    }
}

#[test]
fn invalid_invocations_exit_with_two_without_printing_reports() {
    // Cargo.toml 一定存在，但内容不是 JSON。用它覆盖读取成功、解析失败这一条路径。
    for args in [vec![], vec!["Cargo.toml"], vec!["one", "two"]] {
        let output = Command::new(env!("CARGO_BIN_EXE_httpcheck"))
            .args(args)
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(2));
        assert!(output.stdout.is_empty());
        assert!(!output.stderr.is_empty());
    }
}
