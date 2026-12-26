//! 通过同一份含坏行的文件，区分“没有请求这行”和“跳过了错误”。

use std::process::{Command, Output};

fn run(args: &[&str]) -> Output {
    // env! 在编译时读取 Cargo 提供的路径。前者定位被测程序，后者让子进程在包根目录解析 fixtures。
    // output 收集退出状态和两个输出流，得到 Ok(Output) 仍要单独核对退出状态。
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
    // 同一份输入去掉上限，前一行已写出且不会收回。因此要同时比较标准输出、错误和退出状态。
    let full = run(&["fixtures/bad.txt"]);
    assert!(!full.status.success());
    assert_eq!(full.stdout, short.stdout);
    assert!(String::from_utf8(full.stderr).unwrap().contains("第 3 行"));
    // 上限 0 是合法的 usize，不请求样本。负数连参数解析都无法通过。
    let empty = run(&["fixtures/bad.txt", "0"]);
    assert!(empty.status.success());
    assert!(empty.stdout.is_empty());
    assert!(!run(&["fixtures/bytes.txt", "-1"]).status.success());
}
