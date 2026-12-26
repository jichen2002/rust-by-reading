//! 先用整数隔离窗口规则，再用内存输入输出验证行边界与错误路径。

use std::io::{self, Cursor, Write};
use tail::{Window, read_tail, write_tail};

#[test]
fn the_evicted_value_returns_to_the_caller() {
    let mut window = Window::new(2);
    assert_eq!(window.push(10), None);
    assert_eq!(window.push(20), None);
    assert_eq!(window.push(30), Some(10));
    // 可以多次借用查看。最后的 into_iter 按值取走窗口。
    assert_eq!(window.iter().next(), Some(&20));
    assert_eq!(window.iter().count(), 2);
    assert_eq!(window.into_iter().collect::<Vec<_>>(), [20, 30]);
    assert_eq!(Window::new(0).push(42), Some(42));
}

#[test]
fn zero_does_not_even_advance_the_cursor() {
    // Cursor 给内存字节加上当前位置并实现 BufRead。把 &mut input 交给函数，
    // 返回后还能用 position() 检查读取了多少字节，哪怕输入本身并非 UTF-8。
    let mut input = Cursor::new(b"\xff\n");
    let empty = read_tail(&mut input, 0).unwrap();
    assert_eq!(empty.iter().count(), 0);
    assert_eq!(input.position(), 0);
}

#[test]
fn several_wraps_keep_blank_lines_and_original_terminators() {
    let raw = "很长的第一行\n2\n3\n4\n5\n6\n\n七\r\n八";
    let window = read_tail(Cursor::new(raw), 3).unwrap();
    // Vec<u8> 实现 Write，写入时在末尾追加字节。传 &mut output，保留向量核对结果。
    let mut output = Vec::new();
    write_tail(window, &mut output).unwrap();
    assert_eq!(output, "\n七\r\n八".as_bytes());
}

#[test]
fn huge_limit_does_not_preallocate_an_empty_window() {
    // [..] 选取整个范围，借成 &[u8]。这个切片引用本身也实现了 BufRead。
    let window = read_tail(&b"one\n"[..], usize::MAX).unwrap();
    assert_eq!(window.iter().count(), 1);
}

#[test]
fn flush_errors_are_not_lost() {
    // 用只在刷新时报错的目标模拟延迟写入失败。
    // 没有字段的结构体也能实现 trait，名称 Broken 本身就能构造这个值。
    struct Broken;
    impl Write for Broken {
        fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
            Ok(bytes.len())
        }
        fn flush(&mut self) -> io::Result<()> {
            // 由返回类型推断 into 的目标是 io::Error。write 成功，只有 flush 返回这个错误。
            Err(io::ErrorKind::BrokenPipe.into())
        }
    }
    let window = read_tail(&b"one"[..], 1).unwrap();
    assert_eq!(
        write_tail(window, Broken).unwrap_err().kind(),
        io::ErrorKind::BrokenPipe
    );
}
