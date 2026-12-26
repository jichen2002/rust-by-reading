//! 走真实标准输入，核对两种分发方式的输出和错误边界。
use std::io::Write;
use std::process::{Command, Output, Stdio};

fn run(mode: &str, data: &[u8]) -> Output {
    // Cargo 在编译集成测试时提供可执行文件路径，env! 直接把它嵌进测试程序。
    // 三条管道分别用于写入请求、检查报告和检查诊断，spawn 后子进程已可运行。
    let mut child = Command::new(env!("CARGO_BIN_EXE_middleware"))
        .arg(mode)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    // take 从 Option 中移走写端，留下 None。Write::write_all 写完后临时写端
    // 在分号处关闭，子进程的 lines() 才能读到 EOF，父进程随后收集输出。
    child.stdin.take().unwrap().write_all(data).unwrap();
    child.wait_with_output().unwrap()
}

#[test]
fn same_contract_through_both_dispatch_paths() {
    for mode in ["static", "dynamic"] {
        // include_bytes! 编译时读入文件，字节数组引用可直接当作 &[u8] 传给 run。
        let out = run(mode, include_bytes!("../fixtures/paths.txt"));
        assert!(out.status.success());
        assert_eq!(out.stdout, "404\n200 青山\n200 blue\n429\n".as_bytes());
        assert!(out.stderr.is_empty());
    }
}

#[test]
fn malformed_input_keeps_earlier_output() {
    // b"…" 可以用十六进制转义写入非法 UTF-8 字节。第一行已写出，第二行会让读取失败。
    let out = run("dynamic", b"/api/ok\n\xff");
    assert!(!out.status.success());
    assert_eq!(out.stdout, b"200 ok\n");
    assert!(!out.stderr.is_empty());
    assert!(!run("other", b"").status.success());
}
