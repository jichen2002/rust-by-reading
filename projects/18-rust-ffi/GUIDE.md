## 一次调用为什么要穿过语言边界四次？

**相关路线**　[内存与 FFI][r-memory] · [符号与库速查][lookup]

`measure` 接收一份字节切片。先调用 C，C 再调用 Rust。里面的 Rust 函数把校验结果交还给 C，最后 C 把整份统计交回外层。这个分工让读者可以在同一趟运行中看到两个调用方向，以及错误原路返回的过程。

| 次序 | 代码位置 | 谁持有数据 | 此时可以读什么 |
|---|---|---|---|
| 1 | `main` | `Vec<u8>` 持有整份输入 | 15 个原始字节，尚未验证编码 |
| 2 | Rust 的 `measure` 调 C 的 `rbr_measure` | 原向量仍在，Rust 另留一块输出空间 | C 可以读取输入，尚不能读取输出 |
| 3 | C 调 Rust 的 `rbr_count_utf8` | C 提供一个局部 `size_t` 的地址 | Rust 从同一段字节得到 `&str` 或错误 |
| 4 | Rust 返回 C | C 在成功分支得到 11 | 读取局部计数，再扫描字节序列，累计两个 LF |
| 5 | C 返回 Rust | Rust 得到初始化完成的 `Stats` | 输出三个数字，随后释放向量 |

<a id="input"></a><a id="p18-input"></a>

### 同一份输入，这次为什么读成字节？

[01 的入口][p01-input] 要直接按词统计，读入 `String` 时就要求文本是合法的 UTF-8。这里要观察 C 怎样转交编码错误，校验留给回调。沿 [`main.rs`](https://github.com/jichen2002/rust-by-reading/blob/master/projects/18-rust-ffi/src/main.rs) 读，注意前后两个 `?` 取出的类型不同。

| 位置 | 成功值 | 失败路径 |
|---|---|---|
| `read_to_end(&mut bytes)?;` | `usize`，这次追加了多少字节。分号丢弃数字，向量保留数据 | IO 错误直接从 `main` 返回，可能已追加的部分数据不会交给 C |
| `measure(&bytes).map_err(…)?` | `Stats`，三个字段都已写完 | 闭包把整数状态码转成 `io::Error`。`2` 匹配编码错误，`other` 绑定其余错误码 |

[`Read::read_to_end`](https://doc.rust-lang.org/std/io/trait.Read.html#method.read_to_end) 也能用于内存中的字节切片。下面特意放一个已有字节，分清“新增字节数”和“向量总长度”。`b"…"` 是字节串，`\xff` 能直接表示十六进制的 FF。

```rust
use std::io::Read;

let mut source: &[u8] = b"a\xff";
let mut bytes = vec![b'!'];
let added = source.read_to_end(&mut bytes).unwrap();
assert_eq!(added, 2);
assert_eq!(bytes, b"!a\xff");
assert!(source.is_empty());
assert!(str::from_utf8(&bytes).is_err());
```

这里的 `mut source` 允许读取过程把切片更新为尚未读过的后缀，原字节保持不变。换成[进程测试](https://github.com/jichen2002/rust-by-reading/blob/master/projects/18-rust-ffi/tests/cli.rs)里的管道，写完几字节还不足以表示输入结束。父进程在 `write_all` 所在语句末尾释放取出的写端，子进程才有机会读到 EOF，继续调用 `measure`。

**回看**　[15 · 借用结束后，谁还负责数组里的值][p15-invariant]

<a id="abi"></a>

### 1　先让双方说清楚同一份数据

对照 [measure.h](https://github.com/jichen2002/rust-by-reading/blob/master/projects/18-rust-ffi/c/measure.h) 与 [lib.rs](https://github.com/jichen2002/rust-by-reading/blob/master/projects/18-rust-ffi/src/lib.rs)。ABI 约定了函数跨编译单元如何传递参数和返回值。`extern "C"` 选择目标平台的 C 调用约定。结构体还需要单独约定内存布局。

| 此例使用的 C 类型 | 对应 Rust 类型 | 需要双方共同保证的事 |
|---|---|---|
| `const unsigned char *` | `*const u8` | 按字节读取，读取期间内存保持有效且内容不变 |
| `size_t` | `usize` | 目标平台两边大小一致，长度按字节计 |
| `size_t *` | `*mut usize` | 指向可写且对齐的一份计数结果 |
| `RbrStats *` | `*mut Stats` | 字段顺序、类型和对齐一致 |
| `int` | `std::ffi::c_int` | 约定 0 成功，1 参数错误，2 编码错误 |

`#[repr(C)]` 让 `Stats` 按 C 结构体的规则排列，字段之间仍可能有填充。不能据此推出所有 Rust 类型都能直接传给 C。`&[u8]` 携带长度，`Vec` 还拥有分配，`Result` 也有自己的类型语义。这里显式拆出数据指针和长度，输出结构体写到调用者提供的地址，返回值只负责状态。

`unsafe extern "C" { … }` 是 Rust 对外部已有定义的声明，声明里的 `rbr_measure` 由 [C 文件](https://github.com/jichen2002/rust-by-reading/blob/master/projects/18-rust-ffi/c/measure.c) 提供。反方向由 Rust 定义 `pub unsafe extern "C" fn rbr_count_utf8`。`#[unsafe(no_mangle)]` 让链接符号使用约定的函数名。程序必须保证没有同名符号冲突，因此这里选用带项目前缀的名字。

**回看**　[15 · 从槽位数算出分配布局][p15-allocation]

<a id="safety"></a>

### 2　同一个 unsafe 在三个位置各管什么？

1. 声明外部代码时，Rust 编译器看不到 C 的类型检查过程。编写者要核对函数签名，只有名字相同仍可能接错参数。
2. 函数签名上的 `unsafe fn` 把安全前提交给调用方。Rust 不能仅凭 `*const u8` 知道这段存储还有多久有效。具体要求写在导出函数的安全说明里。
3. 函数内部的 `unsafe { … }` 只围住需要额外证明的操作。旁边的注释分别说明谁提供地址、输入为什么仍可读、输出为什么可写。普通的边界检查与错误处理仍写成安全代码。

`input.as_ptr()` 和 `input.len()` 来自同一份切片。C 只在调用期间读输入。若 C 想在稍后异步使用地址，这个接口就不够了，需要重新约定由谁持有分配、何时释放。与 [15 的动态数组][p15-slice] 相同，指针值还在并不能保证它指向的对象还在。

**空输入是一个容易漏掉的差异。** 头文件允许空指针搭配长度 0。`slice::from_raw_parts` 即使构造空切片也要求非空且对齐。因此先判断长度，为零时直接用 `&[]`。非零时检查地址与长度上界，再依靠调用约定保证字节已初始化且位于同一分配中。下面只用安全 Rust 展示指针与长度共同表达的内容。

```rust
let input = b"a\0b";
assert_eq!(input.len(), 3);
let text = str::from_utf8(input).unwrap();
assert_eq!(text.chars().count(), 3);
assert!(std::ffi::CString::new(&input[..]).is_err());
```

`CString` 需要为结尾的零字节保留特殊含义，这份输入中间的零会分割传统 C 字符串。本项目的 C 循环只检查下标和长度。`chars` 数的是 Unicode 标量值，组合字符可能包含多个标量值。

<a id="uninit"></a>

**输出的安全条件要反过来看。** `MaybeUninit::<Stats>::uninit()` 预留一个位置，此时还没有可读的 `Stats`。`as_mut_ptr` 把位置交给 C。C 也有一个尚未写入的 `size_t scalars`。先跟踪坏字节 `0xff`。

- `str::from_utf8` 返回错误，内部 Rust 函数交回 2，没有写 `scalars`。
- C 看见非零立即返回，既不读 `scalars`，也不触碰三字段结构体。
- Rust 外层交回 `Err(2)`，调用者没有机会读取未初始化的内存。

只有全部字段写完，C 才能返回 0。此时 `assume_init` 取出值。它不会帮忙检测哪个字段没写过，正确性取决于刚才核对过的所有成功路径。错误码也避免把 Rust 的错误对象跨语言传递。导出入口没有依赖输入的 `unwrap`，程序不能指望 Rust 的 panic 穿过普通 C 调用边界后还能正常返回。

**回看**　[15 · 从裸指针读走一个元素后怎样记账][p15-unsafe]

<a id="build"></a>

### 3　Cargo 如何把两份实现接在一起？

[build.rs](https://github.com/jichen2002/rust-by-reading/blob/master/projects/18-rust-ffi/build.rs) 作为独立程序在构建机运行。`cc` 放在 `[build-dependencies]`，由它选择目标平台的 C 编译器，把 `measure.c` 编译、归档并向 Cargo 发出链接信息。头文件中的声明让 C 能编译对 Rust 函数的调用。最终链接可执行文件时，两个方向的符号才都获得对应的实现。

两条 `cargo::rerun-if-changed` 通知 Cargo 在头文件或 C 源码变化后重新执行脚本。它们能触发重新构建，无法替代核对 ABI。测试从 Rust 安全入口实际穿过 C，再对照 Rust 标准库算出的结果，另有一例用旧值填满输出结构体，确认解码失败时三个字段都未改变。

**回看**　[14 · 从词法单元识别结构体和字段][p14-tokens]

核对 [外部块](https://doc.rust-lang.org/reference/items/external-blocks.html)、[unsafe 属性](https://doc.rust-lang.org/edition-guide/rust-2024/unsafe-attributes.html)、[切片构造的安全条件](https://doc.rust-lang.org/std/slice/fn.from_raw_parts.html)、[MaybeUninit](https://doc.rust-lang.org/std/mem/union.MaybeUninit.html) 和 [cc](https://docs.rs/cc/latest/cc/)。

[lookup]: ../../READING.md#lookup
[p01-input]: ../01-textstat/GUIDE.md#input
[p14-tokens]: ../14-derive-builder/GUIDE.md#tokens
[p15-allocation]: ../15-mini-vec/GUIDE.md#allocation
[p15-invariant]: ../15-mini-vec/GUIDE.md#invariant
[p15-slice]: ../15-mini-vec/GUIDE.md#slice
[p15-unsafe]: ../15-mini-vec/GUIDE.md#unsafe
[r-memory]: ../../READING.md#r-memory
