//! 从实际输出顺序检验 FIFO 轮询和一次让出，另测运行前拒绝坏行。
use std::io::Write;
use std::process::{Command, Output, Stdio};

fn run(data: &[u8]) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_mini-executor"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(data).unwrap();
    child.wait_with_output().unwrap()
}

#[test]
fn pages_interleave_until_shorter_jobs_finish() {
    let out = run(include_bytes!("../fixtures/jobs.txt"));
    assert!(out.status.success());
    assert_eq!(
        out.stdout,
        b"draft 1/3\nmemo 1/2\nbill 1/1\ndraft 2/3\nmemo 2/2\ndraft 3/3\n"
    );
    assert!(out.stderr.is_empty());
    // 零字节输入没有任何任务，run 应该直接越过等待循环。
    let empty = run(b"");
    assert!(empty.status.success() && empty.stdout.is_empty());
}

#[test]
fn invalid_job_prevents_partial_execution() {
    // 每次先登记一个有效任务，再构造坏行。最后一个空字符串会留下真正的空行。
    for bad in ["a 0", "a 1001", "a 2 extra", "a", ""] {
        let out = run(format!("ok 2\n{bad}\n").as_bytes());
        assert!(!out.status.success() && out.stdout.is_empty());
        assert!(String::from_utf8_lossy(&out.stderr).contains("第 2 行"));
    }
}
