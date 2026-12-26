//! 把累计字节数变成每个采样区间的增量。先读 samples 如何解析输入，
//! 再看 Deltas::next 如何保存上一项。两个阶段都由调用方索取数据。

use std::io::{self, BufRead};
use std::iter::FusedIterator;

/// 每次取一行并解析为无符号整数。失败时保留原始行号，空行也算错误。
pub fn samples(reader: impl BufRead) -> impl Iterator<Item = io::Result<u64>> {
    // lines 消耗 reader，返回的迭代器因此拥有读取器，可以离开这个函数。
    reader.lines().enumerate().map(|(index, result)| {
        let number = index + 1;
        let line =
            result.map_err(|e| io::Error::new(e.kind(), format!("第 {number} 行读取失败: {e}")))?;
        line.trim().parse::<u64>().map_err(|e| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                format!("第 {number} 行计数无效: {e}"),
            )
        })
    })
}

/// 两次相邻采样之间的变化。计数回退时把当前值当作重置后的新计数。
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
        // inspect 在上游真的交出一项时才执行。Cell 允许测试在迭代器存活时读取计数。
        let count = std::cell::Cell::new(0);
        let input = samples(&b"100\n160\n160\nbad\n"[..]).inspect(|_| count.set(count.get() + 1));
        let mut deltas = Deltas::new(input);
        assert_eq!(count.get(), 0);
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
