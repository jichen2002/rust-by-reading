//! 从输入中保留最后 N 行。用 `Window<String>` 保存行，用 BufRead / Write 隔离 IO。
//! 每行包含读到的原始行尾。读到 EOF 才写出，读取失败时不输出不完整的窗口。

// VecDeque 是标准库双端队列。下面从尾部追加，从头部移走最旧元素。
use std::collections::VecDeque;
use std::io::{self, BufRead, Write};

/// 先进先出的窗口。T 可以是有所有权的字符串，也可以是整数等其他类型。
/// 字段私有，外部必须经过 push 更新队列，因而不能突破行数上限。
pub struct Window<T> {
    limit: usize,
    items: VecDeque<T>,
}

// 第一个 <T> 声明泛型参数，第二个 <T> 把参数用于 Window 这个类型。
impl<T> Window<T> {
    /// 上限只决定何时淘汰，不按用户传入的数字提前分配空间。
    pub fn new(limit: usize) -> Self {
        Self {
            limit,
            // 上面的 limit 是 limit: limit 的简写。这里由字段声明推断出 VecDeque<T>。
            items: VecDeque::new(),
        }
    }

    /// 取走新元素的所有权，交回本次被挤出的元素。容量为零时原样退回。
    pub fn push(&mut self, item: T) -> Option<T> {
        if self.limit == 0 {
            return Some(item);
        }
        // if 表达式的两条路径都产生 Option<T>。先弹出再追加，长度始终不超过上限。
        let evicted = if self.items.len() == self.limit {
            self.items.pop_front()
        } else {
            None
        };
        self.items.push_back(item);
        evicted
    }

    /// 只查看，按从旧到新的顺序借出元素。迭代器的借用来自当前窗口。
    pub fn iter(&self) -> impl Iterator<Item = &T> + '_ {
        self.items.iter()
    }
}

// Item 指每轮交出的值，IntoIter 指负责逐一交付的迭代器，都是这个 trait 的关联类型。
// 按值接收窗口时，for 使用这一份实现。直接复用标准库队列已有的迭代器。
impl<T> IntoIterator for Window<T> {
    type Item = T;
    type IntoIter = std::collections::vec_deque::IntoIter<T>;

    fn into_iter(self) -> Self::IntoIter {
        self.items.into_iter()
    }
}

/// 读 UTF-8 文本，保留最后 limit 行。输入可以是文件缓冲区、标准输入锁或内存中的字节。
/// 零行直接返回。遇到 IO 错误或非法 UTF-8 时把错误交给调用者。
///
/// ```
/// let window = tail::read_tail(&b"one\ntwo\nthree"[..], 2).unwrap();
/// assert_eq!(window.iter().map(String::as_str).collect::<Vec<_>>(), ["two\n", "three"]);
/// assert_eq!(window.into_iter().next().unwrap(), "two\n");
/// ```
pub fn read_tail<R>(mut input: R, limit: usize) -> io::Result<Window<String>>
where
    R: BufRead,
{
    // mut input 允许 read_line 可变借用输入并推进位置。where 限定 R 必须实现 BufRead。
    let mut window = Window::new(limit);
    if limit == 0 {
        return Ok(window);
    }

    let mut line = String::new();
    // read_line 将字节追加到 String 中，返回读取的字节数。空行也至少有一个 LF。
    while input.read_line(&mut line)? != 0 {
        // 右边先把 line 移入窗口。若挤出旧行，就用它接收下一行，否则拿一个空串。
        // 接收者是 Option<String>，None 时才调用 String::default() 创建空串。
        line = window.push(line).unwrap_or_default();
        // clear 把长度归零，保留旧行已经分配的空间。此时窗口里的新行不受影响。
        line.clear();
    }
    Ok(window)
}

/// 取走窗口并原样写出。每行写完即可释放。写入或刷新失败会返回错误。
pub fn write_tail(window: Window<String>, mut out: impl Write) -> io::Result<()> {
    for line in window {
        // read_line 保留行尾，直接写字节可以保留 CRLF，也不会给最后一行额外补 LF。
        out.write_all(line.as_bytes())?;
    }
    out.flush()
}
