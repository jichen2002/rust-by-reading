//! 用小型动态数组保存可撤销的编辑记录。先读 MiniVec 的安全接口，再核对 Buffer 的分配。
//!
//! 始终满足 len <= cap。只有 0..len 保存着本容器拥有的、已初始化的 T。
//! 非零大小的 T 在 cap > 0 时有一块独占分配，其他情形用对齐的非空占位指针。

use std::alloc::{Layout, alloc, dealloc, handle_alloc_error, realloc};
use std::marker::PhantomData;
use std::mem::size_of;
use std::ptr::{self, NonNull};
use std::slice;

/// 可追加、弹出和借用的动态数组。没有克隆、原始指针导出或并发承诺。
pub struct MiniVec<T> {
    buf: Buffer<T>,
    len: usize,
    // 显式表达逻辑上拥有 T，不存放实际的 T。真正销毁元素的是下方的 Drop 实现。
    owns: PhantomData<T>,
}

// 空容器里还没有 T，所以实现 Default 不必要求 T: Default。
impl<T> Default for MiniVec<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T> MiniVec<T> {
    /// 创建空数组。第一次追加非零大小的元素时才分配。
    pub fn new() -> Self {
        Self {
            buf: Buffer {
                // 先放一个非空且按 T 对齐的占位地址。它不能用来读写非零大小的数据。
                ptr: NonNull::dangling(),
                // T 默认满足 Sized，编译时已知的字节数仍可以是 0，例如 ()。
                // 这时容量只受元素计数上限约束，无须为元素分配字节。
                cap: if size_of::<T>() == 0 { usize::MAX } else { 0 },
            },
            len: 0,
            owns: PhantomData,
        }
    }

    /// 取得 value 的所有权。容量不能表示时 panic，不改变原数组。
    pub fn push(&mut self, value: T) {
        // 零大小类型也要检查元素个数，否则 len + 1 可能回绕。
        let next = self.len.checked_add(1).expect("元素数量溢出");
        if next > self.buf.cap {
            self.buf.grow();
        }
        // SAFETY: 旧 len 小于新容量，目标地址对齐且属于尚未初始化的下一个槽。
        // ZST 的偏移字节数为零，对齐的占位地址即可。write 不会尝试析构旧值。
        unsafe { self.buf.ptr.as_ptr().add(self.len).write(value) };
        self.len = next;
    }

    /// 移出最后一个元素，空数组返回 None。弹出不会缩小分配。
    pub fn pop(&mut self) -> Option<T> {
        // checked_sub 在空数组时返回 None，? 直接从本函数返回 None。
        self.len = self.len.checked_sub(1)?;
        // SAFETY: 新 len 指向刚从有效前缀中移出的、对齐且已初始化的最后一个元素。
        // read 后该槽按未初始化处理，容器不会再析构已转交给调用者的值。
        Some(unsafe { self.buf.ptr.as_ptr().add(self.len).read() })
    }

    /// 只借出已初始化的元素。切片存活且还会被使用时，不能同时可变借用容器。
    pub fn as_slice(&self) -> &[T] {
        // SAFETY: ptr 非空且对齐。非空字节范围属于同一块合法分配，Layout 限制其大小。
        // 前 len 项都有效，共享借用阻止扩容或移出，返回引用的生命周期受 &self 限制。
        unsafe { slice::from_raw_parts(self.buf.ptr.as_ptr(), self.len) }
    }
}

impl<T> Drop for MiniVec<T> {
    fn drop(&mut self) {
        // live 的类型是 *mut [T]，携带地址和长度。这里只构造裸指针，没有创建 &mut [T]。
        // 只指定有效前缀。把析构交给整个切片，保留标准的展开清理。
        let live = ptr::slice_from_raw_parts_mut(self.buf.ptr.as_ptr(), self.len);
        // SAFETY: len 个值仍由本容器独占，全部已初始化且对齐，本次恰好析构一次。
        unsafe { ptr::drop_in_place(live) };
        // 本方法结束后，Rust 继续析构字段，Buffer 才释放底层分配。
    }
}

/// 只管理原始分配。cap 按元素计数，即使没有活元素也要按原分配容量释放。
struct Buffer<T> {
    ptr: NonNull<T>,
    cap: usize,
}

/// 计算翻倍后的槽数和布局。在触碰分配器之前拒绝个数溢出和字节数超限。
fn next_layout<T>(cap: usize) -> (usize, Layout) {
    // .max(1) 让初次扩容从零变成一个槽。乘法溢出时 expect 已经触发 panic。
    let next = cap.checked_mul(2).expect("容量溢出").max(1);
    let layout = Layout::array::<T>(next).expect("数组布局超出允许范围");
    (next, layout)
}

impl<T> Buffer<T> {
    /// 仅由非零大小元素在容量不足时调用。扩容成功后旧指针不可再使用。
    fn grow(&mut self) {
        assert_ne!(size_of::<T>(), 0);
        let (next, new_layout) = next_layout::<T>(self.cap);
        let raw = if self.cap == 0 {
            // SAFETY: next 至少为 1，T 非零大小，布局合法且字节数非零。
            unsafe { alloc(new_layout) }
        } else {
            let old = Layout::array::<T>(self.cap).expect("旧布局有效");
            // SAFETY: ptr 来自全局分配器，old 与原分配完全一致。新旧都是 T 数组，
            // 对齐相同，新大小非零且通过布局检查。此时没有借出的切片。
            unsafe { realloc(self.ptr.as_ptr().cast(), old, new_layout.size()) }
        };
        // raw 是 *mut u8，赋值目标 NonNull<T> 让 cast 推断出 *mut T。转换只改变指针类型。
        // 返回空指针表示分配失败。标准分配错误处理函数不返回，成功才更新元数据。
        self.ptr = NonNull::new(raw.cast()).unwrap_or_else(|| handle_alloc_error(new_layout));
        self.cap = next;
    }
}

impl<T> Drop for Buffer<T> {
    fn drop(&mut self) {
        if self.cap != 0 && size_of::<T>() != 0 {
            let layout = Layout::array::<T>(self.cap).expect("已分配的布局有效");
            // SAFETY: 只有此字段拥有分配，布局与最近一次申请一致，元素已经由外层销毁。
            unsafe { dealloc(self.ptr.as_ptr().cast(), layout) };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    use std::panic::catch_unwind;
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[test]
    fn grows_and_reuses_slots_without_duplicating_owners() {
        // 每个 Tracked 都借用同一个 Cell。get 复制计数，set 经共享引用写回新值。
        // 这里用单线程内部可变性统计析构次数，不用给每个元素独占的 &mut 引用。
        struct Tracked<'a>(&'a Cell<usize>);
        impl Drop for Tracked<'_> {
            fn drop(&mut self) {
                self.0.set(self.0.get() + 1);
            }
        }
        let drops = Cell::new(0);
        let mut values = MiniVec::new();
        assert!(values.pop().is_none());
        for _ in 0..33 {
            values.push(Tracked(&drops));
        }
        // last 仍拥有取出的值。复用空槽不会析构它，drop(values) 也只负责留下的元素。
        let last = values.pop().unwrap();
        values.push(Tracked(&drops));
        assert_eq!(drops.get(), 0);
        drop(values);
        assert_eq!(drops.get(), 33);
        drop(last);
        assert_eq!(drops.get(), 34);
    }

    #[test]
    fn zst_still_has_one_drop_per_logical_value() {
        static DROPS: AtomicUsize = AtomicUsize::new(0);
        // 提高地址对齐要求，仍不引入任何字段。Flag 不占字节，无法把对计数器的引用存进去。
        #[repr(align(64))]
        struct Flag;
        impl Drop for Flag {
            fn drop(&mut self) {
                // 原子加一并返回旧值，这里只用副作用。Relaxed 不承担发布其他数据的职责。
                DROPS.fetch_add(1, Ordering::Relaxed);
            }
        }
        assert_eq!(size_of::<Flag>(), 0);
        let mut flags = MiniVec::new();
        for _ in 0..7 {
            flags.push(Flag);
        }
        assert_eq!(flags.as_slice().len(), 7);
        assert!(flags.as_slice().as_ptr().is_aligned());
        // pop 返回 Some(Flag)。销毁整个 Option 时，它持有的 Flag 也会被析构。
        drop(flags.pop());
        assert_eq!(DROPS.load(Ordering::Relaxed), 1);
        drop(flags);
        assert_eq!(DROPS.load(Ordering::Relaxed), 7);
    }

    #[test]
    fn high_alignment_and_contents_survive_growth() {
        #[repr(align(256))]
        struct Aligned(u32);
        let mut values = MiniVec::new();
        for n in 0..20 {
            values.push(Aligned(n));
            assert!(values.as_slice().as_ptr().is_aligned());
        }
        // rev 反向取出范围中的整数，从 19 到 0，恰好对应弹出顺序。
        for n in (0..20).rev() {
            assert_eq!(values.pop().unwrap().0, n);
        }
        assert!(values.as_slice().is_empty());
    }

    #[test]
    fn rejects_count_and_layout_overflow_without_allocating() {
        // catch_unwind 在栈展开时把 panic 转成 Err。先触发槽数翻倍溢出，
        // 再让槽数仍可表示、但总字节数超过合法布局上限。两次都不会真的申请内存。
        assert!(catch_unwind(|| next_layout::<u8>(usize::MAX)).is_err());
        assert!(catch_unwind(|| next_layout::<u64>(isize::MAX as usize / 8)).is_err());
        // () 无需存储字节。用模块内的字段模拟已经有 usize::MAX 个逻辑元素。
        let mut units = MiniVec::<()>::new();
        units.len = usize::MAX;
        // move 把整个容器交给闭包，展开后外层不会再使用这个模拟边界状态的值。
        assert!(catch_unwind(move || units.push(())).is_err());
    }

    #[test]
    fn unwinding_one_destructor_still_visits_the_remaining_elements() {
        static DROPS: AtomicUsize = AtomicUsize::new(0);
        struct Item(bool);
        impl Drop for Item {
            fn drop(&mut self) {
                DROPS.fetch_add(1, Ordering::Relaxed);
                assert!(!self.0, "模拟一个元素析构失败");
            }
        }
        assert!(
            catch_unwind(|| {
                let mut values = MiniVec::new();
                // 仅中间一项会 panic。计数达到 3 才能说明清理过程仍访问了最后一项。
                for broken in [false, true, false] {
                    values.push(Item(broken));
                }
            })
            .is_err()
        );
        assert_eq!(DROPS.load(Ordering::Relaxed), 3);
    }
}
