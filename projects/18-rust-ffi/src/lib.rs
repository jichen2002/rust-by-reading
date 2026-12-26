//! Rust 的安全接口 measure 把输入借给 C，C 同步调用 Rust 的 rbr_count_utf8。
//! 只有最外层使用 Result。跨边界传指针、字节长度和整数状态码，双方均不保留指针。

use std::ffi::c_int;
use std::mem::MaybeUninit;
use std::slice;

/// 字段顺序与 c/measure.h 的 RbrStats 一致。scalars 包括换行符。
#[repr(C)]
#[derive(Debug, PartialEq, Eq)]
pub struct Stats {
    pub lines: usize,
    pub scalars: usize,
    pub bytes: usize,
}

// 由 C 文件定义。编译器无法核对另一种语言里的声明，声明者要保证签名与 ABI 一致。
unsafe extern "C" {
    fn rbr_measure(data: *const u8, len: usize, out: *mut Stats) -> c_int;
}

/// 统计一段文本。成功时 C 已写出全部字段，失败保留 C 状态码（2 表示非 UTF-8）。
///
/// ```
/// let s = rust_ffi::measure("a\0水".as_bytes()).unwrap();
/// assert_eq!((s.lines, s.scalars, s.bytes), (1, 3, 5));
/// ```
pub fn measure(input: &[u8]) -> Result<Stats, c_int> {
    // MaybeUninit 只为一个 Stats 预留对齐的存储，此时不能把它读成三个 usize。
    let mut result = MaybeUninit::<Stats>::uninit();
    // SAFETY: input 的指针与长度来自同一切片，整个同步调用期间可读。
    // 输出独立且可写，C 不保留任一指针。双方已按同一份头文件约定字段和状态码。
    let status = unsafe { rbr_measure(input.as_ptr(), input.len(), result.as_mut_ptr()) };
    if status != 0 {
        return Err(status);
    }
    // SAFETY: C 只有在逐一写完 lines、scalars、bytes 后才返回 0。
    Ok(unsafe { result.assume_init() })
}

/// 给 C 调用的 UTF-8 计数器。成功返回 0，空指针误用或长度超限为 1，解码失败为 2。
/// 失败时不写 out。函数不分配、不解引用空指针，也不把 Rust 的错误类型交给 C。
///
/// # Safety
///
/// 非零长度的非空 data 必须指向同一分配内连续的 len 个已初始化字节，读取期间不可修改。
/// 非空 out 必须对齐、可写一个 usize，并与输入不重叠。两个指针都只借用到函数返回。
// SAFETY: rbr_count_utf8 是本库唯一提供的同名 C 符号。链接时使用项目前缀避免名称碰撞。
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rbr_count_utf8(data: *const u8, len: usize, out: *mut usize) -> c_int {
    if out.is_null() || len > isize::MAX as usize || (len != 0 && data.is_null()) {
        return 1;
    }
    // C 接受 (NULL, 0)。即使长度为零，from_raw_parts 也要求非空且对齐的地址。
    let bytes = if len == 0 {
        &[]
    } else {
        // SAFETY: 先检查了非空和长度上限。内存可读、位于同一分配等条件由调用方保证。
        unsafe { slice::from_raw_parts(data, len) }
    };
    // from_utf8 校验后借出同一段字节作为 &str，不分配 String。
    // let … else 让失败路径在这里返回，后面的 text 已经是可用的字符串切片。
    let Ok(text) = str::from_utf8(bytes) else {
        return 2;
    };
    // SAFETY: out 已检查非空，其余写入条件见公开契约。write 无需读取旧值。
    unsafe { out.write(text.chars().count()) };
    0
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ptr;

    #[test]
    fn c_caller_can_pass_null_for_empty_input_only() {
        // 用 99 区分“没有写输出”和“写入 0”。下方 &mut count 可转为 *mut usize。
        // ptr::null() 与 null_mut() 分别构造只读、可写形式的空指针，指向类型由参数推断。
        let mut count = 99;
        // SAFETY: 传入明确由接口处理的空指针分支，非空输出指向局部的 usize。
        unsafe {
            assert_eq!(rbr_count_utf8(ptr::null(), 1, &mut count), 1);
            assert_eq!(count, 99);
            assert_eq!(rbr_count_utf8(ptr::null(), 0, ptr::null_mut()), 1);
            assert_eq!(rbr_count_utf8(ptr::null(), 0, &mut count), 0);
        }
        assert_eq!(count, 0);
    }

    #[test]
    fn c_leaves_output_untouched_on_error() {
        let bad = [0xff];
        let mut stats = Stats {
            lines: 9,
            scalars: 8,
            bytes: 7,
        };
        // SAFETY: 输入可读一个字节，输出独占且对齐。非法 UTF-8 是数据错误。
        assert_eq!(unsafe { rbr_measure(bad.as_ptr(), 1, &mut stats) }, 2);
        assert_eq!((stats.lines, stats.scalars, stats.bytes), (9, 8, 7));
    }

    #[test]
    fn line_boundaries_include_nuls_and_unterminated_last_lines() {
        // \0 表示内嵌零字节，\u{301} 是组合重音。e 与重音合看像一个字，chars 却给出两项。
        for input in [
            "", "\n", "\r\n", "a\0水", "💡\n\n", "a\nb", "a\rb", "e\u{301}",
        ] {
            let stats = measure(input.as_bytes()).unwrap();
            assert_eq!(stats.lines, input.lines().count());
            assert_eq!(stats.scalars, input.chars().count());
            assert_eq!(stats.bytes, input.len());
        }
    }
}
