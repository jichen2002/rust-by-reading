//! 把累计字节数变成每个采样区间的增量。先读 samples 如何解析输入，
//! 再看 Deltas::next 如何保存上一项。两个阶段都由调用方索取数据。

use std::io::{self, BufRead};
use std::iter::FusedIterator;

/// 每次取一行并解析为无符号整数。失败时保留原始行号，空行也算错误。
/// 解析错误是迭代器交出的一项，是否继续读取由调用者决定。对照同一份输入，
/// `samples` 仍能继续读到 9，`Deltas` 拒绝跨过坏行计算差值。
///
/// ```rust
/// use iterkit::{Deltas, samples};
///
/// // &[u8] 自身可以复制。两个读取器各自推进切片的位置，共享同一段只读字节。
/// let input = &b"7\n\n9\n11"[..];
/// let mut raw = samples(input);
/// assert_eq!(raw.next().unwrap().unwrap(), 7);
/// assert!(raw.next().unwrap().is_err());
/// assert_eq!(raw.next().unwrap().unwrap(), 9);
///
/// let mut changes = Deltas::new(samples(input));
/// assert!(changes.next().unwrap().is_err());
/// assert!(changes.next().is_none());
/// ```
pub fn samples(reader: impl BufRead) -> impl Iterator<Item = io::Result<u64>> {
    // BufRead::lines 消耗 reader，迭代器因此拥有读取器。map 里的闭包在索取下一项时执行。
    // enumerate 给每个读行结果配上从零开始的下标，闭包参数按值拆开 (usize, io::Result<String>)。
    reader.lines().enumerate().map(|(index, result)| {
        let number = index + 1;
        // 读取失败时保留错误类别，补上行号。这个 ? 只会提前退出当前闭包，交出一个 Err。
        let line =
            result.map_err(|e| io::Error::new(e.kind(), format!("第 {number} 行读取失败: {e}")))?;
        // trim 借用去掉两端空白的子串。parse 的错误来自整数解析，map_err 把它改成 InvalidData。
        // 这里直接交出 Result，所以成功的 u64 和失败的 io::Error 都能离开这一轮的局部字符串。
        line.trim().parse::<u64>().map_err(|e| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                format!("第 {number} 行计数无效: {e}"),
            )
        })
    })
}

/// 两次相邻采样之间的变化。计数回退时把当前值当作重置后的新计数。
// Debug 让断言能打印差异，PartialEq 按字段比较，Eq 还承诺相等关系具有自反性。
#[derive(Debug, PartialEq, Eq)]
pub struct Delta {
    /// 本区间增加的字节数，遇到重置时仅计入新计数。
    pub bytes: u64,
    /// 当前采样值是否比上一项小。
    pub reset: bool,
}

/// 包住任意符合输入约定的迭代器，除上一项外不保存采样历史。
pub struct Deltas<I> {
    source: I,
    previous: Option<u64>,
    done: bool,
}

impl<I> Deltas<I> {
    /// 只保存上游。调用 next 之前不会请求任何样本。
    pub fn new(source: I) -> Self {
        Self {
            source,
            previous: None,
            done: false,
        }
    }
}

impl<I> Iterator for Deltas<I>
where
    // Item = ... 限制上游的关联类型。具体的迭代器类型 I 仍由调用者选择。
    I: Iterator<Item = io::Result<u64>>,
{
    // 本层则定义自己的关联类型。一次 next 可能得到一个增量、一个错误或迭代结束。
    type Item = io::Result<Delta>;

    fn next(&mut self) -> Option<Self::Item> {
        while !self.done {
            let current = match self.source.next() {
                Some(Ok(value)) => value,
                // 错误作为一项交给调用者。下一次调用直接结束，避免跨过坏行计算差值。
                Some(Err(error)) => {
                    self.done = true;
                    return Some(Err(error));
                }
                None => {
                    self.done = true;
                    return None;
                }
            };
            // replace 写入本次读数并返回旧的 Option。首个样本只建立基准。
            let Some(last) = self.previous.replace(current) else {
                // 回到当前 next 内部的 while，继续索取第二份读数。此时不能对调用者返回 None。
                continue;
            };
            let reset = current < last;
            // 先判断回退，只有能安全相减时才执行减法。
            let bytes = if reset { current } else { current - last };
            return Some(Ok(Delta { bytes, reset }));
        }
        None
    }
}

// 标记 trait 没有额外方法。done 保证返回过 None 之后不会再恢复，即使上游会恢复。
impl<I> FusedIterator for Deltas<I> where I: Iterator<Item = io::Result<u64>> {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn requests_only_the_samples_needed_for_each_interval() {
        // 0 没有后缀，也没有别的约束要求特定整数类型，故这里推断为 Cell<i32>。
        // Cell 的 get 复制整数，set 替换整数。两者只借用 &self，观察闭包和断言可以共享 count。
        let count = std::cell::Cell::new(0);
        // [..] 选取整个范围，前面的 & 借出字节切片。标准库已为 &[u8] 实现 BufRead。
        // inspect 把 &io::Result<u64> 交给观察闭包，_ 忽略内容，原样本仍会交给 Deltas。
        let input = samples(&b"100\n160\n160\nbad\n"[..]).inspect(|_| count.set(count.get() + 1));
        let mut deltas = Deltas::new(input);
        assert_eq!(count.get(), 0);
        // 两次 unwrap 分别要求“还有一项”和“这一项没有出错”。
        assert_eq!(deltas.next().unwrap().unwrap().bytes, 60);
        assert_eq!(count.get(), 2);
        assert_eq!(deltas.next().unwrap().unwrap().bytes, 0);
        assert_eq!(count.get(), 3);
    }

    #[test]
    fn a_bad_sample_ends_the_series() {
        let mut items = Deltas::new(samples(&b"7\n\n9\n11"[..]));
        assert!(
            items
                .next()
                .unwrap()
                .unwrap_err()
                .to_string()
                .contains("第 2 行")
        );
        assert!(items.next().is_none());
        assert!(items.next().is_none());
    }

    #[test]
    fn short_series_and_resets_do_not_underflow() {
        assert_eq!(Deltas::new(samples(&b""[..])).count(), 0);
        assert_eq!(Deltas::new(samples(&b"7"[..])).count(), 0);
        let input = [Ok(u64::MAX), Ok(0), Ok(u64::MAX)];
        // 即使三项都是 Ok，元素的类型仍是 io::Result<u64>。io::Error 不能 Copy，
        // 所以这次按值迭代会移走整个数组，与导读中的 [u64; 2] 不同。
        // collect 目标是 io::Result<Vec<Delta>>。全成功才交出向量，遇到第一个 Err 就停止收集。
        let changes = Deltas::new(input.into_iter())
            .collect::<io::Result<Vec<_>>>()
            .unwrap();
        assert_eq!(
            changes,
            [
                Delta {
                    bytes: 0,
                    reset: true
                },
                Delta {
                    bytes: u64::MAX,
                    reset: false
                }
            ]
        );
    }
}
