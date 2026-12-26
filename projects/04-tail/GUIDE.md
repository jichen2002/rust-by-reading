## 先看同一条管道里的三行

**相关路线**　[借用与所有权][r-values] · [惰性迭代][r-iter] · [泛型与关联类型][r-types] · [静态与动态分发][r-dispatch] · [同步与异步 IO][r-network] · [符号与库速查][lookup]

`printf 'a\nb\nc' | cargo run -q -p tail -- 2` 最终输出 `b\nc`。读到第二行时，程序还不知道将来是否有第三行。若立刻输出 `a`，再收到 `c` 时就来不及撤回。因此程序需要一个能装下最近两行的容器，读到 EOF 再统一写出。

<a id="args"></a>

### 入口先分清缺失、空串和非法数字

`raw` 是命令行交出的 `OsString`。`raw.to_str()` 可能因为编码不合法返回 `None`，这也是为什么 `ok_or_else(usage)?` 要放在数字检查前。`usage` 指函数本身，只有 `None` 才会调用它。若改写成 `ok_or(usage())`，会先求出参数，哪怕已有合法文本也要构造一次错误。下面用一个会立即失败的函数验证成功路径。

```rust
fn unexpected() -> &'static str {
    panic!("已有文本，不应构造错误")
}
let text = Some("2").ok_or_else(unexpected);
assert_eq!(text, Ok("2"));
assert!("".bytes().all(|b| b.is_ascii_digit()));
assert!("".parse::<usize>().is_err());
assert!(!"+2".bytes().all(|b| b.is_ascii_digit()));
```

| 传入的第一个参数 | 入口经历的检查 |
|---|---|
| 没有提供 | `args.next()` 为 `None`，在 `let … else` 返回用法错误 |
| `""` | `all` 只要找不到反例就返回 `true`。没有任何字节时，闭包一次也不会执行。`parse` 随后拒绝空串 |
| `"+2"` | 读到加号时 `all` 就停止。只允许 ASCII 数字是这个命令规定的输入格式 |
| `"0"` | 成功得到 `0usize`。若给了路径，`File::open` 仍先执行，`read_tail` 才会跳过读取 |

[03 的数字换算][p03-error] 需要区分具体解析错误，这里统一打印用法。`map_err(|_| usage())` 只在 `parse` 失败时调用闭包，`_` 忽略传入的解析错误。`ok_or_else` 处理的是 `None`，没有错误值可传，所以它只需要一个零参数函数。

**接着读**　[06 · `drain(..)` 怎样取走线程句柄][p06-ranges]

<a id="generic"></a>

## 1　参数不同，怎样走进同一个函数？

从 [main.rs](https://github.com/jichen2002/rust-by-reading/blob/master/projects/04-tail/src/main.rs) 的 `match path` 开始看。`Some(path)` 时 `File::open` 可能失败，成功后用 `BufReader` 为文件增加缓冲。`None` 时 `stdin().lock()` 给出一个持有标准输入锁的对象。两者都提供按行读取的能力，具体类型却不同。

| 调用位置 | `R` 实际指什么 | 缓冲与状态 |
|---|---|---|
| 有路径的分支 | `BufReader<File>` | 标准库维护文件读取缓冲区 |
| 无路径的分支 | `StdinLock<'_>` | 在锁保护下访问标准输入 |
| 零行测试 | `&mut Cursor<&[u8; 2]>` | 从内存读，调用者保留光标方便检查位置 |

`read_tail<R>(mut input: R, limit: usize) -> io::Result<Window<String>> where R: BufRead` 可以读成“调用者给出一个具体类型 R，只要它实现了 BufRead，我就能读它”。`mut input` 允许在函数里可变地借用这个参数，`read_line` 要推进读取位置。按值传入的 R 也可以本身就是一个可变引用，表格最后一行就采用了这种写法。

`<R: BufRead>` 和单独写 `<R> … where R: BufRead` 在这里给出同一个限制。`where` 让有多个约束的签名容易分行。两条路径分别调用泛型函数，`?` 解开成功值后都交出 `Window<String>`，所以 `match` 的两臂能统一。若试图先把 `BufReader<File>` 和 `StdinLock` 直接放到同一个 `match` 里再传给函数，两个具体类型就对不上。

再看 [库中的三个接口](https://github.com/jichen2002/rust-by-reading/blob/master/projects/04-tail/src/lib.rs)。

| 写法 | 谁决定具体类型 | 为什么这样写 |
|---|---|---|
| `input: R` 且 `R: BufRead` | 调用者 | 可以在多个位置写同一个类型名 `R` |
| `out: impl Write` | 调用者 | 只用一次，无须为它起名。终端锁和 `&mut Vec<u8>` 都能传入 |
| `-> impl Iterator<Item = &T> + '_` | 实现者 | 隐藏某一种具体迭代器，调用者能看到元素类型和借用关系 |

前两种是静态分发。编译器可以为实际用到的类型生成相应代码。参数位置两次独立写 `impl Write` 可以对应不同类型。若参数都写成同一个 `W: Write` 中的 `W`，它们就要统一到同一个类型。需要在运行时通过统一引用使用不同的读取器时，还有 `&mut dyn BufRead` 这条路，它通过 trait 对象调用方法。

**回看**　[03 · 指定 `Span` 后怎样推断错误类型][p03-inference]

**接着读**　[08 · 重放时怎样锁定文件并回到开头][p08-replay] · [08 · 各分支先转成同一种 `Response`][p08-response] · [09 · 给不同方法选择够用的泛型约束][p09-bounds]

<a id="buffer"></a>

## 2　窗口保存的是哪一份字符串？

先将 `T` 代入 `String`。`Window<String>` 就是一个 `usize` 上限和一个 `VecDeque<String>`。`VecDeque` 是标准库的双端队列，从前端取最老的一项，从后端追加最新的一项，两端操作的摊销开销为常数。与直接删除 `Vec` 的首元素相比，不必每次移动其余所有元素。

恢复成 `impl<T> Window<T>`。第一个 `<T>` 在这份实现中**声明**一个类型参数，第二个 `<T>` 把参数**传给**窗口类型。换成[09 · 同时声明键和值的类型][p09-bounds]，仍然可以按这个顺序读。窗口只移动元素，从不查看其内容，所以不必要求 `T: Clone` 或 `T: Copy`。测试还用同一份代码放入整数。`Self` 在这里是这一整个 `Window<T>`。

`push(&mut self, item: T) -> Option<T>` 暂时独占借用窗口，同时**拿走一个元素**。窗口没有满时返回 `None`，满时把最旧元素包进 `Some` 交还。上限为 0 时没人能留下，原样退还新元素。函数内部能直接修改私有字段，调用者只能通过这个接口改变队列。

设上限为 2。用 A、B、C 标出三份 `String`，看 `line = window.push(line).unwrap_or_default()` 这行代码。等号右边先取走旧的 `line`，左边随后获得另一份可写的字符串。`None` 时 `unwrap_or_default` 用 `String::default()` 创建空串。

| 刚读到 | 进入窗口的值 | 窗口，从旧到新 | 交给下一轮的缓冲区 |
|---|---|---|---|
| `a\n` | A | A | 空的 B |
| `b\n` | B | A、B | 空的 C |
| `c` | C | B、C | 取回 A，清空内容 |
| EOF | 没有新行 | B、C | A 随函数返回而释放 |

`read_line` 追加到已有字符串，返回的是这次读入的字节数。空行至少有一个换行字节，只有读到 EOF 且没有新字节时才返回 `Ok(0)`。因此取回 A 后必须 `clear`。它将长度置零，保留容量供未来使用。若后来的行更长，仍可能扩容。`String` 的移动只转移它管理缓冲区的责任，无需逐字节复制整行。

[02 的搜索结果][p02-borrow] 能借用一整份稳定的原文。这里若把切片留在窗口里，再试图清空同一份字符串，下一次查看切片时它原来指向的文本就没了。编译器会在修改处拒绝这组冲突的借用。

```compile_fail,E0502
let mut line = String::from("a\n");
let kept = line.as_str();
line.clear();
assert_eq!(kept, "a\n");
```

另一种合法选择是 `line.clone()` 后把副本推入窗口。它能让单个读取缓冲区一直留在手边，代价是每行都要复制字符。当前做法把所有权交给窗口，再把淘汰的字符串拿来复用。

**接着读**　[06 · 共享查询词，匹配行随报告返回][p06-tasks] · [07 · 同一条连接怎样先读后写][p07-local-io] · [09 · 更新访问顺序为什么可能要遍历队列][p09-cost]

<a id="iter"></a><a id="p04-iter"></a>

## 3　同一个 for，拿到的是引用还是值？

先看底层的 `VecDeque`。把 `for` 后面的表达式改一点，元素的类型就随之变化。

```rust
use std::collections::VecDeque;
let mut lines = VecDeque::from([String::from("a"), String::from("b")]);
for line in &lines {                 // line: &String
    assert_eq!(line.len(), 1);
}
for line in &mut lines {             // line: &mut String
    line.push('\n');
}
let mut output = String::new();
for line in lines {                  // line: String
    output.push_str(&line);
}                                    // 每轮结束后释放一个 String
assert_eq!(output, "a\nb\n");
```

`for` 会使用 `IntoIterator::into_iter`。它按值接收交给它的对象，这个对象可能是一个引用。标准库对上述三种接收者分别有实现。自定义的 `Window` 是新类型，不会自动继承字段的实现。本项目只提供下面两种所需的访问方式。

- `window.iter()` 借用窗口。返回值的 `Item = &T` 说明每次借出什么。方法的输出引用跟随 `&self` 的借用，`+ '_` 表示让编译器推断返回迭代器的存活约束。只读遍历结束后还能再次使用窗口。
- `for line in window` 取走整个窗口。`impl<T> IntoIterator for Window<T>` 选择 `Item = T`，再用 `IntoIter` 指定真正执行 `next` 的类型。`into_iter(self)` 把队列移出窗口，交给标准库实现。`write_tail` 正好用这种方式把 `String` 一行一行取走。

最后，`write_all` 尝试写完每行的全部字节，`flush` 将待写内容交给下层。读阶段用 `?` 提前退出时根本不会进入写阶段。若最后刷新时才出错，函数仍需将错误交给调用者。[测试](https://github.com/jichen2002/rust-by-reading/blob/master/projects/04-tail/tests/window.rs) 中的 `Broken` 专门模拟了这条路径。

**回看**　[02 · 命令怎样调用库、统一分支返回值][p02-cli] · [02 · 修改计数器的闭包为什么仍能过滤][p02-fn-traits]

**接着读**　[11 · 按值遍历数组后何时还能用它][p11-array-copy] · [11 · 第一次 `next` 为何要读两行][p11-next]

<a id="io-test"></a>

### 不打开文件，怎样确认没有读取或漏掉写入错误？

[窗口测试](https://github.com/jichen2002/rust-by-reading/blob/master/projects/04-tail/tests/window.rs) 让输入和输出各承担一项检查。输入端用 `Cursor::new(b"\xff\n")` 包住一段非法 UTF-8。传入 `&mut input` 并请求零行，调用成功且 `input.position() == 0`，说明没有推进光标。传入 `input` 本身也能调用，但随后就无法再向它查询位置。

输出端给 `Broken` 实现 `Write`。`write` 报告成功接收全部字节，`flush` 才返回 `BrokenPipe`。测试用 `unwrap_err()` 要求整个调用失败，再用 `kind()` 核对错误类别。若删掉最后一次刷新，即使前面的 `write_all` 都成功，这个测试也会发现差异。

**接着读**　[05 · 模块内测试能直接构造哪些输入][p05-testing] · [08 · 确认写入前，日志要经过哪些步骤][p08-journal]

核对 [BufRead::read_line](https://doc.rust-lang.org/std/io/trait.BufRead.html#method.read_line)、[VecDeque](https://doc.rust-lang.org/std/collections/struct.VecDeque.html)、[String::clear](https://doc.rust-lang.org/std/string/struct.String.html#method.clear)、[impl Trait](https://doc.rust-lang.org/reference/types/impl-trait.html) 和 [IntoIterator](https://doc.rust-lang.org/std/iter/trait.IntoIterator.html)。

[lookup]: ../../READING.md#lookup
[p02-borrow]: ../02-minigrep/GUIDE.md#borrow
[p02-cli]: ../02-minigrep/GUIDE.md#cli
[p02-fn-traits]: ../02-minigrep/GUIDE.md#fn-traits
[p03-error]: ../03-spanfmt/GUIDE.md#error
[p03-inference]: ../03-spanfmt/GUIDE.md#inference
[p05-testing]: ../05-slowlog/GUIDE.md#testing
[p06-ranges]: ../06-pargrep/GUIDE.md#ranges
[p06-tasks]: ../06-pargrep/GUIDE.md#tasks
[p07-local-io]: ../07-httpcheck/GUIDE.md#local-io
[p08-journal]: ../08-kvserve/GUIDE.md#journal
[p08-replay]: ../08-kvserve/GUIDE.md#replay
[p08-response]: ../08-kvserve/GUIDE.md#response
[p09-bounds]: ../09-lru-cache/GUIDE.md#bounds
[p09-cost]: ../09-lru-cache/GUIDE.md#cost
[p11-array-copy]: ../11-iterkit/GUIDE.md#array-copy
[p11-next]: ../11-iterkit/GUIDE.md#next
[r-dispatch]: ../../READING.md#r-dispatch
[r-iter]: ../../READING.md#r-iter
[r-network]: ../../READING.md#r-network
[r-types]: ../../READING.md#r-types
[r-values]: ../../READING.md#r-values
