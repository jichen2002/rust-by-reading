## 动态数组里的三个数字

**相关路线**　[内存与 FFI][r-memory] · [符号与库速查][lookup]

从仓库根目录运行 `cargo run -q -p mini-vec < projects/15-mini-vec/fixtures/draft.txt`，得到“标题”和“正文”两行。程序先添加三行，撤销两行，再添加一行。最后重新用到的那个槽，原来归谁所有？

<a id="invariant"></a>

### 1. 从编辑器的安全接口开始

`main.rs` 通过 `use mini_vec::MiniVec;` 导入本包的库。包名里的连字符在 Rust 路径里换成下划线。`MiniVec::new()` 创建空容器，第一次 `draft.push(text.to_owned())` 让编译器知道这里的 `T` 是 `String`。`line.strip_prefix("add ")` 只借出当前输入行的一部分，`to_owned` 把这段内容复制为能独立存活的字符串。

反过来看 `draft.pop().ok_or_else(invalid)?;`。`pop` 的返回值是 `Option<String>`。空容器得到 `None`，此时才调用捕获了行号的 `invalid`，把失败变成 `io::Error`。非空时得到 `Some(String)`，`ok_or_else` 将它变为 `Ok(String)`，`?` 取出其中的所有权。语句没有绑定这个值，因此分号处就会释放这段正文。可对照 [02 的借用结束与变量析构][p02-last-use]。

按元素计数的 `len`、按槽计数的 `cap` 和每槽的字节数 `size_of::<T>()` 要分开看。`String` 自身负责管理正文的字节。扩容时移动的是连续排列的 `String` 值，无须逐个复制它们拥有的正文。

| 指令 | len | cap | 数组仍拥有的值 |
|---|---:|---:|---|
| 初始 | 0 | 0 | 空 |
| `add 标题` | 1 | 1 | 标题 |
| `add 草稿` | 2 | 2 | 标题、草稿 |
| `add 第三行` | 3 | 4 | 标题、草稿、第三行 |
| `undo` | 2 | 4 | 标题、草稿 |
| `undo` | 1 | 4 | 标题 |
| `add 正文` | 2 | 4 | 标题、正文 |

`MiniVec<T>` 内部由 `Buffer<T>` 管理地址和容量，外层字段 `len` 管理已经初始化的元素。每个安全方法入口和正常返回时都要满足三件事。

1. `len <= cap`。只有 `0..len` 是合法的 `T`，余下的槽不能作为 `T` 读取或析构。
2. 当元素字节数 `size_of::<T>() > 0` 且容量 `cap > 0` 时，`ptr` 指向独占的、按 `T` 对齐的整块分配。其余情况指针也要非空、对齐，但没有需要释放的存储。
3. 每个仍在数组内的值都由它负责析构。取走的值交给调用者，不能重复释放。

**接着读**　[18 · 保留原始字节，把文本检查留给后续][p18-input]

<a id="marker"></a>

`NonNull<T>` 排除了空指针值。它无法证明目标已经初始化、存储仍有效或当前拥有独占访问权。`PhantomData<T>` 是零大小标记，让类型显式表达“逻辑上持有 T”，参与编译器对类型关系的判断。例如，含引用的类型能否用在要求更短借用的位置，涉及型变。当前结构已有 `Drop` 实现，编译器的析构检查已会考虑泛型 `T`，这里保留标记是为了写明拥有关系。

标记本身不会执行元素析构，也不会让裸指针自动获得跨线程共享能力。编译器推导自动 trait 时也会考虑标记里的类型。可对照 [17 的 Send 和 Sync][p17-send]，以及 [21 用 `PhantomData<Rc<()>>` 限制执行器跨线程移动的例子][p21-owner]。

<a id="sized"></a>

#### 元素满足 Sized，为什么还要检查字节数？

`MiniVec<T>` 的类型参数默认有 `T: Sized` 约束。它要求编译时知道一个 `T` 占多少字节，答案可以是零。标准库的 [`size_of::<T>()`](https://doc.rust-lang.org/std/mem/fn.size_of.html) 返回一个 `usize`。这里把约束显式写出来，方便看清它允许哪些类型。

```rust
fn slot_bytes<T: Sized>() -> usize {
    std::mem::size_of::<T>()
}
assert_eq!(slot_bytes::<u32>(), 4);
assert_eq!(slot_bytes::<()>(), 0);
assert!(slot_bytes::<&str>() > 0);
```

`&str` 是引用，引用自身的大小固定。去掉 `&` 就变成了字符串切片类型 `str`，不同切片可以包含不同数量的字节。仅凭类型无法确定这个值占多少字节，调用处就无法满足 `T: Sized`。

```compile_fail,E0277
fn slot_bytes<T: Sized>() -> usize {
    std::mem::size_of::<T>()
}
let _ = slot_bytes::<str>(); // E0277，str 不满足 Sized
```

[09 的查找方法][p09-borrow] 用 `?Sized` 放宽了查询类型的约束，因为它只接收引用。这里要把元素按值放入一组等宽的槽。`MiniVec<()>` 是合法的，`new` 给它的逻辑容量是 `usize::MAX`，仍然不用为槽分配内存。

<a id="allocation"></a>

### 2. 第三次追加为什么申请四个槽？

`push` 开始时用 `checked_add(1)` 计算下一长度。已有 2 个值且容量正好为 2 时，下一长度 3 超出容量，进入 `Buffer::grow`。这个例子选择容量翻倍，首次从 0 增至 1。这里的增长策略由本项目决定。

| 步骤 | 具体保障 |
|---|---|
| `cap.checked_mul(2)` | 先检查元素个数能否用 `usize` 表示 |
| `Layout::array::<T>(next)` | 根据元素大小和对齐计算字节布局，拒绝超过 `isize::MAX` 等不合法的布局 |
| `alloc(new_layout)` | 第一次分配。这里已排除零大小类型，也保证槽数至少为 1 |
| `realloc(ptr, old, new_layout.size())` | 非首次扩容使用旧容量重建原布局。元素类型没变，对齐不变。成功时保留旧内容，新增加的空间仍未初始化 |

两个溢出检查都在访问分配器之前进行。这里用标准库直接观察布局，整个片段不申请内存。

```rust
use std::alloc::Layout;

let four = Layout::array::<u64>(4).unwrap();
assert_eq!(four.size(), 32);
assert_eq!(four.align(), std::mem::align_of::<u64>());
assert!(Layout::array::<u64>(usize::MAX).is_err());
```

`realloc` 可能移动分配。成功后必须改用返回的指针，即使地址看起来没有变化。`NonNull::new(raw.cast())` 把字节指针转成目标元素指针并检查是否为空。空指针表示分配失败，`handle_alloc_error` 负责不返回的错误处理。只有成功后才保存新容量。扩容有时需要移动已有的全部元素，连续追加时翻倍策略让平均每次搬移的元素数保持常数量级。

**接着读**　[18 · `repr(C)` 与调用约定各管什么][p18-abi]

<a id="unsafe"></a>

### 3. 逐个检查裸指针操作

`unsafe { … }` 允许在这个块里执行某些需要额外前提的操作。调用者只看到安全的 `push`、`pop` 和 `as_slice`，所以实现者必须为它们接受的全部合法输入维护上述条件。`// SAFETY:` 是说明推理依据的注释约定，编译器不会替我们验证它。

**追加。** `ptr.as_ptr()` 得到 `*mut T`，`add(self.len)` 以元素为单位偏移。扩容检查已保证这个位置在容量之内。`write(value)` 直接初始化槽，跳过对旧内容的析构。如果用普通赋值替换，可能试图析构一个从未初始化过的 `String`。写成功后才增加长度。

**弹出。** `self.len.checked_sub(1)?` 遇到 0 就从返回 `Option<T>` 的 `pop` 返回 `None`。非空时先缩短有效前缀，再用 `read()` 按值取出刚移出前缀的元素。`read` 不会清除槽里的旧字节，容器必须从此把它当成未初始化位置。`undo` 的成功路径里，取出的 `String` 在语句末释放。后来再追加“正文”时直接用 `write` 覆盖该位置即可。

**接着读**　[18 · 输出参数什么时候可以读][p18-uninit]

<a id="slice"></a>

**借用。** `slice::from_raw_parts(ptr, len)` 要求同一块存储中的有效前缀，非空且对齐的指针，合法的总字节数，以及借用期间稳定的内容。若传入 `cap`，样例最后两个未初始化的槽也会被当成 `String`。`as_slice(&self) -> &[T]` 依靠生命周期省略把返回切片与 `&self` 关联起来。切片还要使用时，安全代码不能再借到 `&mut self` 去扩容。下面用接口相同的标准容器展示编译器阻止的调用顺序。

```compile_fail,E0502
let mut lines = vec![String::from("标题")];
let old = lines.as_slice();
lines.push(String::from("正文"));
println!("{}", old[0]);
```

**接着读**　[16 · 守卫如何调用内部值的方法][p16-deref] · [18 · 从外部指针构造切片的前提][p18-safety]

<a id="drop"></a><a id="p15-drop"></a>

### 4. 数组离开作用域时会发生什么？

`MiniVec::drop` 用 `ptr::slice_from_raw_parts_mut` 构造有效前缀的切片裸指针，交给 `ptr::drop_in_place` 原地析构。样例里会依次释放“标题”和“正文”。当元素的析构函数在正常执行中首次 panic 且程序使用栈展开时，切片的清理逻辑仍会尝试析构其余元素。

随后 Rust 自动析构字段。`Buffer::drop` 以 **cap = 4** 对应的布局调用 `dealloc`，即使最终只剩 2 个值，也必须和申请时的布局一致。把原始分配放在独立的字段里，使外层析构展开时也能运行字段清理。遇到进程中止或展开途中再次 panic，不能依赖后续析构。

最后看零大小类型。`()` 和没有字段的 `struct Flag;` 可以不占任何字节，但 `Flag` 仍然可以实现 `Drop`。这时本项目令 `cap = usize::MAX`，使用 `NonNull::dangling()` 提供对齐的非空占位指针。它没有关联的可读写字节，不能拿来访问非零大小的数据。零大小元素的逻辑数量由 `len` 记录，偏移的字节数始终是零。计数仍然要检查溢出，弹出和销毁仍要按元素个数执行。

测试给 `Flag` 加上 `#[repr(align(64))]` 后追加 7 次，弹出并释放一个，再销毁整个容器。累计析构次数从 1 到 7。另一项测试使用带实际数据且按 256 字节对齐的类型，检查每轮扩容后的地址和取回的内容。

**接着读**　[16 · 第二次申请失败，谁归还第一个对象][p16-drop]

<a id="drop-count"></a>

#### 怎样验证“恰好释放一次”？

[库中的三个测试](https://github.com/jichen2002/rust-by-reading/blob/master/projects/15-mini-vec/src/lib.rs) 让析构函数留下可以观察的计数。只比较最终输出看不出这些差别。

| 测试对象 | 如何记录 | 为什么这个数值重要 |
|---|---|---|
| `Tracked<'_>` | 每项借用同一个 `Cell<usize>`。通过共享引用也能 `get` 旧数、`set` 新数，见 [11 的观测计数][p11-inspect] | 追加 33 项，弹出一项保存在 `last`，再添加一项。此时计数为 0，销毁容器后为 33，单独销毁 `last` 才到 34 |
| `Flag` | 空结构体没有字段，析构时访问函数内声明的 `static DROPS`。`AtomicUsize` 允许共享访问，`fetch_add` 原子加一 | `#[repr(align(64))]` 把对齐要求提高到 64 字节。即使大小为 0，`is_aligned()` 仍必须为真，析构也仍按逻辑数量执行 |
| `Item(bool)` | 先计数，仅中间那一项触发 panic。`catch_unwind` 在栈展开时把失败交回测试 | 必须同时看到 `Err` 和累计 3 次析构，才能确认异常发生且最后一项也被清理 |

计数器仅记录事件次数，没有依靠它传递其他内存里的值。这里使用 `Ordering::Relaxed`，具体保证可对照 [17 的等待次数][p17-ordering]。[`catch_unwind`](https://doc.rust-lang.org/std/panic/fn.catch_unwind.html) 只能捕获发生栈展开的 panic，不能拦截进程中止。

### 核对依据

[Rustonomicon · 零大小类型](https://doc.rust-lang.org/nomicon/vec/vec-zsts.html) · [PhantomData](https://doc.rust-lang.org/nomicon/phantom-data.html) · [布局](https://doc.rust-lang.org/std/alloc/struct.Layout.html) · [分配器的 realloc 契约](https://doc.rust-lang.org/std/alloc/trait.GlobalAlloc.html#method.realloc) · [ptr::write](https://doc.rust-lang.org/std/ptr/fn.write.html) · [ptr::read](https://doc.rust-lang.org/std/ptr/fn.read.html) · [切片的前提](https://doc.rust-lang.org/std/slice/fn.from_raw_parts.html) · [drop_in_place](https://doc.rust-lang.org/std/ptr/fn.drop_in_place.html)

[lookup]: ../../READING.md#lookup
[p02-last-use]: ../02-minigrep/GUIDE.md#last-use
[p09-borrow]: ../09-lru-cache/GUIDE.md#borrow
[p11-inspect]: ../11-iterkit/GUIDE.md#inspect
[p16-deref]: ../16-object-pool/GUIDE.md#deref
[p16-drop]: ../16-object-pool/GUIDE.md#drop
[p17-ordering]: ../17-bounded-queue/GUIDE.md#ordering
[p17-send]: ../17-bounded-queue/GUIDE.md#send
[p18-abi]: ../18-rust-ffi/GUIDE.md#abi
[p18-input]: ../18-rust-ffi/GUIDE.md#input
[p18-safety]: ../18-rust-ffi/GUIDE.md#safety
[p18-uninit]: ../18-rust-ffi/GUIDE.md#uninit
[p21-owner]: ../21-mini-runtime/GUIDE.md#owner
[r-memory]: ../../READING.md#r-memory
