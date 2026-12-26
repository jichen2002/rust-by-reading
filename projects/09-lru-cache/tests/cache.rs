//! 既检查对外结果，也检查下一次淘汰的顺序。用不能克隆的值约束接口。

use lru_cache::LruCache;
use std::io::Write;
use std::process::{Command, Output, Stdio};

#[test]
fn updates_refresh_and_misses_leave_the_queue_alone() {
    let mut c = LruCache::new(2.try_into().unwrap());
    c.put("a", 1);
    c.put("b", 2);
    assert_eq!(c.put("a", 3), None);
    assert_eq!(c.get("missing"), None);
    assert_eq!(c.keys().copied().collect::<Vec<_>>(), ["b", "a"]);
    assert_eq!(c.put("c", 4), Some(("b", 2)));
    assert_eq!(c.get("a"), Some(&3));
}

#[test]
fn values_need_no_clone_and_borrowed_keys_need_no_allocation() {
    struct Handle(u32);
    let mut c = LruCache::new(1.try_into().unwrap());
    c.put(vec![1_u8, 2], Handle(9));
    // Vec<u8> 可以借成 [u8]。get 的参数与容器里的键有不同的类型。
    assert_eq!(c.get(&[1_u8, 2][..]).unwrap().0, 9);
    let (key, value) = c.put(vec![3], Handle(10)).unwrap();
    assert_eq!((key, value.0), (vec![1, 2], 9));
}

fn run(input: &[u8]) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_lru-cache"))
        .arg("2")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(input).unwrap();
    child.wait_with_output().unwrap()
}

#[test]
fn read_changes_the_victim() {
    let r = run(include_bytes!("../fixtures/routes.txt"));
    assert!(r.status.success() && r.stderr.is_empty());
    assert_eq!(
        r.stdout,
        b"OK\nOK\nHIT 10.0.0.1\nEVICT /cart\nMISS\nHIT 10.0.0.3\n"
    );
}

#[test]
fn invalid_command_keeps_previous_output() {
    let r = run(include_bytes!("../fixtures/bad.txt"));
    assert!(!r.status.success());
    assert_eq!(r.stdout, b"MISS\n");
    assert!(String::from_utf8(r.stderr).unwrap().contains("第 2 行"));
}

#[test]
fn zero_capacity_is_rejected_before_reading() {
    let r = Command::new(env!("CARGO_BIN_EXE_lru-cache"))
        .arg("0")
        .output()
        .unwrap();
    assert!(!r.status.success() && r.stdout.is_empty());
    assert!(String::from_utf8(r.stderr).unwrap().contains("正整数"));
}
