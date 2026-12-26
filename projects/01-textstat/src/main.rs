//! 从标准输入读到 EOF，输出 UTF-8 文本的行数、词数和字节数。
//!
//! 建议先从 main 跟着 input 走进 count，再回来观察结果如何写到标准输出。
//! 这份文本始终由 main 持有，两次遍历都只借用它。

// std 是标准库。花括号把同一路径下的两次导入写在一起。
// self 把 io 模块本身引入作用域，Write 让 writeln! 能使用该 trait 的写入方法。
use std::io::{self, Write};

/// 按顺序返回逻辑行数、以 Unicode 空白分隔的词数和 UTF-8 字节数。
///
/// text 只在统计期间被借用。返回的三个数独立于原文，调用者可以随后释放它。
fn count(text: &str) -> (usize, usize, usize) {
    // fn 的参数写成 名字: 类型。&str 借用一段 UTF-8 文本，usize 是用于长度的无符号整数。
    // let 根据右侧推断出 lines: usize，默认不能重新赋值。
    // lines() 借用原文，逐个产生行切片。Iterator::count 取走的是迭代器。
    // 最后一行即使没有换行符也会计入，末尾的换行符不会再造出一个空行。
    let lines = text.lines().count();

    // 原文仍然有效，可以创建第二个迭代器。连续空白之间不产生空词。
    let words = text.split_whitespace().count();

    // len() 直接读取切片的字节长度。三个 usize 组成一个元组，
    // 末尾不写分号，让这个表达式成为整个函数的返回值。
    (lines, words, text.len())
}

/// 成功时返回 `Ok(())`。标准输入读取失败、文本不是 UTF-8 或输出写入失败时返回 IO 错误。
fn main() -> io::Result<()> {
    // io::Result<()> 是 Result<(), io::Error> 的简写。Ok(()) 表示成功且无需交回数据。
    // stdin() 提供输入句柄。read_to_string 成功时，? 取出拥有文本的 String。
    // 如果读取失败或输入不是有效 UTF-8，? 让 main 提前返回 Err，跳过统计。
    let input = io::read_to_string(io::stdin())?;

    // &input 借用 String，编译器按参数类型将 &String 转为 &str。
    // let 左边的元组模式按位置把返回值拆成三个名字。
    let (lines, words, bytes) = count(&input);

    // 写入需要可变借用，所以用 let mut。out 离开作用域时自动释放输出锁。
    let mut out = io::stdout().lock();
    // ! 表示宏调用。花括号引用上面的变量，writeln! 末尾补一个换行。
    // 直接返回写入结果，成功和失败都与 main 声明的 io::Result<()> 匹配。
    writeln!(out, "{lines} {words} {bytes}")
}
