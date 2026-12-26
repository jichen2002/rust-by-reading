## 为什么调用一次 next 要读两行？

**相关路线**　[惰性迭代][r-iter] · [符号与库速查][lookup]

从仓库根目录运行 `cargo run -q -p iterkit -- projects/11-iterkit/fixtures/bad.txt 1`。文件前三行是 `100`、`160`、`invalid`，程序只写出 `60 ok`，正常退出。关键在最后的 `1`。它限制的是输出区间数，输入需要几条要问中间的适配器。

<a id="item"></a>

### 1. 上游和下游各有自己的 Item

从 `main.rs` 的 `samples(BufReader::new(File::open(path)?))` 开始。打开文件是立即执行的，`samples` 返回时只组装好一条读取管线。`impl BufRead` 表示接收某个支持缓冲读取的具体类型，`-> impl Iterator<Item = io::Result<u64>>` 隐藏内部适配器的具体类型，同时公开它每次能交付什么。

| 位置 | 每次成功索取一项时拿到的值 | 这一层保存什么 |
|---|---|---|
| `reader.lines()` | `io::Result<String>` | 拥有读取器，读取和 UTF-8 解码都可能失败 |
| `.enumerate()` | `(usize, io::Result<String>)` | 当前序号，从 0 开始 |
| `.map(…)` | `io::Result<u64>` | 转换闭包，把序号加一写进错误消息 |
| `Deltas::new(source)` | `io::Result<Delta>` | 上游、上一个读数和结束标记 |
| `.take(limit)` | `io::Result<Delta>` | 剩余可请求的项数 |

**对照阅读**　[03 · 指定 `Span` 后怎样推断错误类型][p03-inference] · [12 · 谁选择请求类型，谁决定响应类型][p12-associated]

<a id="parse-item"></a>

#### `map` 里面的问号会让谁提前返回？

`samples` 返回时，`reader.lines().enumerate().map(…)` 中的闭包还没有执行。索取样本时，闭包拿到 `(index, result)`，第二项是 `io::Result<String>`。`result.map_err(…)?` 在读取失败时给错误补上行号，保留底层的错误类别。这次 `?` 返回到闭包的调用者，迭代器于是交出 `Some(Err(error))`。成功时拿到这一行的 `String`，`line.trim()` 借出子串，整数解析失败则映射为 `io::ErrorKind::InvalidData`。

用 [`samples` 的文档测试](https://github.com/jichen2002/rust-by-reading/blob/master/projects/11-iterkit/src/lib.rs) 可以看出上下游各自的选择。对 `"7\n\n9\n11"` 单独调用 `samples`，第二项是解析错误，再取一项仍会读到 9。套上 `Deltas` 后，第一项直接报告第二行的错误，以后都返回 `None`。最终决定进程失败退出的是 `main` 循环里的 `item?`。这与 [05 中保留或丢弃错误的策略][p05-collect] 可以相互对照。

<a id="first"></a>

#### 同一个 `first` 为什么能返回两种类型？

`Deltas<I>` 的 `I` 是泛型参数。构造时传进哪一种上游，`I` 就是哪种具体类型。真实入口传入 `samples` 返回的迭代器，测试也可以给一个数组调用 `into_iter()`。结构体只是保存这些值，构造时还无须知道从哪里取下一项。

到了 `impl<I> Iterator for Deltas<I>` 才提出 `where I: Iterator<Item = io::Result<u64>>`。`Item = …` 约束**上游**迭代器已经定义的关联类型，保证读到的一定是整数或 IO 错误。本层实现中写的 `type Item = io::Result<Delta>;` 则定义**下游**得到的元素类型。固定 `I` 以后，这个 `Deltas<I>` 实现只有一个 `Item`，使用者无法在每次调用时任选一种元素类型。

下面用标准库的数组迭代器说明 `I::Item` 怎样由输入决定。同一个函数既可接收拥有整数的迭代器，也可接收借出整数的迭代器。

```rust
fn first<I: Iterator>(mut source: I) -> Option<I::Item> {
    source.next()
}

let bytes = [100_u64, 160];
let borrowed: Option<&u64> = first(bytes.iter());
let owned: Option<u64> = first(bytes.into_iter());
assert_eq!(borrowed.copied(), owned);
```

`next(&mut self)` 要修改迭代器内部的进度，因此这里要写 `mut source`。`I::Item` 属于参数类型 `I`，在 `Deltas` 的实现里 `Self::Item` 属于 `Deltas<I>` 自己。两者不必相同。

**回看**　[03 · 指定 `Span` 后怎样推断错误类型][p03-inference]

<a id="array-copy"></a>

#### 按值迭代以后，旧的引用怎么还能用？

对照 [04 中借用和取走容器的区别][p04-iter]。上例有两处复制，发生的时机和对象不同。

| 表达式 | 复制了什么 | 为什么 |
|---|---|---|
| `bytes.into_iter()` | 按值传入整个 `[u64; 2]` 的副本 | `u64` 实现了 `Copy`，因此这个[数组](https://doc.rust-lang.org/std/primitive.array.html)也实现了 `Copy`。原数组仍在，`borrowed` 仍能引用它的首项 |
| `borrowed.copied()` | 当 `Option` 为 `Some` 时，复制引用指向的一个 `u64` | 这里调用的是 [`Option::copied`](https://doc.rust-lang.org/std/option/enum.Option.html#method.copied)，把 `Option<&u64>` 变成 `Option<u64>`，方便同 `owned` 比较 |

把输入换成拥有字符串的数组。`String` 没有实现 `Copy`，`[String; 2]` 也就不能隐式复制。为了看清先后顺序，下面把 `first` 中的 `next` 直接写在调用处。

```compile_fail,E0505
let names = [String::from("A"), String::from("B")];
let borrowed = names.iter().next().unwrap();
let owned = names.into_iter().next().unwrap(); // E0505，试图移走仍被借用的数组
assert_eq!(borrowed, "A");
assert_eq!(owned, "A");
```

只把读取 `borrowed` 的断言提前。此时借用在移动前就能结束，迭代器可以接管数组，交出第一个 `String`。整个过程不需要克隆字符串。这里用到了 [02 的最后使用点][p02-last-use]。

```rust
let names = [String::from("A"), String::from("B")];
let borrowed = names.iter().next().unwrap();
assert_eq!(borrowed, "A");
let owned = names.into_iter().next().unwrap();
assert_eq!(owned, "A");
```

<a id="next"></a>

### 2. 一次 next 可以从上游取几项？

`Deltas::next` 的返回类型展开成 `Option<io::Result<Delta>>`。先看最外层。`None` 意味着没有下一个区间。`Some` 表示有一项可交付，里面的 `Ok` 或 `Err` 再表示能否计算该区间。把坏行变成 `None` 会让调用者误以为日志正常结束。

用 `bytes.txt` 依次调用这个方法。`previous.replace(current)` 把 `Some(current)` 存回字段，同时交出旧的 `Option<u64>`。`let Some(last) = … else { continue; };` 只有在第一次写入基准时进入 `else`，继续的仍是本次 `next` 内部的循环。

| 外层调用 | 从上游取到 | 调用后 previous | 交给调用者 |
|---|---|---|---|
| 第 1 次 | 100、160 | `Some(160)` | 160 减 100，得到 60 |
| 第 2 次 | 160 | `Some(160)` | 两数相等，得到 0 |
| 第 3 次 | 12 | `Some(12)` | 小于旧读数，标记重置并交出 12 |
| 第 4 次 | 37 | `Some(37)` | 从新基准 12 计算，得到 25 |
| 第 5 次 | 文件结束 | `Some(37)` | 设置 `done`，返回 `None` |

若读到坏行，先把 `done` 改成 `true`，再交出一次 `Some(Err(error))`。即使调用者忽略错误继续取，也只能得到 `None`。这样不会在相隔一条坏记录的两个样本之间捏造一个区间。

`Iterator` 接口允许某些实现返回 `None` 后又给出新值。`FusedIterator` 是更强的承诺，第一次结束后永远结束。`Deltas` 的 `done` 使这个承诺成立，不依赖上游自己的行为，因此标记 trait 的实现体为空。

**对照阅读**　[04 · 遍历窗口时借用、修改或取走元素][p04-iter] · [17 · 两个消费者怎样核对漏取与重复][p17-consumers]

<a id="lazy"></a><a id="p11-lazy"></a>

### 3. 为何有坏行也能成功？

`for item in Deltas::new(source).take(limit)` 把适配器交给循环。每轮 `for` 调用 `next` 并匹配外层 `Option`，所以循环体里的 `item` 只剩下 `io::Result<Delta>`。`let delta = item?;` 在失败时从 `main` 提前返回。

对 `bad.txt` 只取一项时，第一次请求消耗两行，`take(1)` 的剩余额度变成 0。此后即使 `for` 再问一次，`take` 也直接回答 `None`。放开上限，下一次请求才会触发 `invalid` 的解析错误。缓冲读取器可能已经把后面的字节读进内存，**解析过几行**和底层做过几次系统调用是两个问题。

[入口](https://github.com/jichen2002/rust-by-reading/blob/master/projects/11-iterkit/src/main.rs) 中 `parse()` 没写类型参数。`match` 两个分支的类型必须统一，另一个分支给出 `usize::MAX`，`Iterator::take` 也要求传入 `usize`。所以上限 `"0"` 可以通过解析，`"-1"` 会触发用法错误。`take(0)` 让文件内容完全不参与计算，但此前 `File::open` 仍然要成功。

**回看**　[02 · 返回迭代器时用 `move` 带走引用][p02-lazy]

<a id="inspect"></a>

#### 测试怎样知道刚才解析了几行？

单测 `requests_only_the_samples_needed_for_each_interval` 把 `inspect` 放在 `samples` 和 `Deltas` 之间。每当上游交出一项，[`Iterator::inspect`](https://doc.rust-lang.org/std/iter/trait.Iterator.html#method.inspect) 就把这一项的引用传给闭包，然后原样向下游交付。闭包参数 `_` 忽略 `&io::Result<u64>`，所以即使交来的是错误也会被计数。若把 `inspect` 移到 `Deltas` 后面，第一次取到区间时只会计到 1，无法验证上游消耗了两个样本。

| 执行到 | 交给下游的区间数 | `count.get()` |
|---|---|---|
| 构造完毕 | 0 | 0 |
| 第一次 `next` 后 | 1 | 2 |
| 第二次 `next` 后 | 2 | 3 |

这里 `Cell::new(0)` 的实参没有后缀，后续操作也没指定别的整数类型，因此推断为 `Cell<i32>`。`get` 复制出整数，`set` 写回新值，这两个方法都只要求 `&self`。闭包只共享借用 `count`，两次推进之间测试也能读取它。对照 [10 的 `RefCell` 守卫][p10-borrow]，这里没有把内部整数的引用交给闭包，读写时无须保留借用守卫。

零条样本不会产生区间。对 n ≥ 1 条合法采样，完整遍历产生 n−1 个区间。增量适配器只保留一个旧值和结束标记，输入侧还要容纳读缓冲和当前行。若要求整份文件都有效才能展示一条结果，可以先验证全部记录，代价是无法在读完之前交付第一个区间。

**对照阅读**　[05 · 用 `fold` 显式传递累积值][p05-reduce] · [15 · 用计数器核对每个元素的析构次数][p15-drop-count]

### 核对依据

[关联类型](https://doc.rust-lang.org/reference/items/associated-items.html#associated-types) · [Iterator::next](https://doc.rust-lang.org/std/iter/trait.Iterator.html#tymethod.next) · [Iterator::take](https://doc.rust-lang.org/std/iter/trait.Iterator.html#method.take) · [Option::replace](https://doc.rust-lang.org/std/option/enum.Option.html#method.replace) · [FusedIterator](https://doc.rust-lang.org/std/iter/trait.FusedIterator.html) · [Cell](https://doc.rust-lang.org/std/cell/struct.Cell.html)

[lookup]: ../../READING.md#lookup
[p02-last-use]: ../02-minigrep/GUIDE.md#last-use
[p02-lazy]: ../02-minigrep/GUIDE.md#lazy
[p03-inference]: ../03-spanfmt/GUIDE.md#inference
[p04-iter]: ../04-tail/GUIDE.md#iter
[p05-collect]: ../05-slowlog/GUIDE.md#collect
[p05-reduce]: ../05-slowlog/GUIDE.md#reduce
[p10-borrow]: ../10-treefs/GUIDE.md#borrow
[p12-associated]: ../12-middleware/GUIDE.md#associated
[p15-drop-count]: ../15-mini-vec/GUIDE.md#drop-count
[p17-consumers]: ../17-bounded-queue/GUIDE.md#consumers
[r-iter]: ../../READING.md#r-iter
