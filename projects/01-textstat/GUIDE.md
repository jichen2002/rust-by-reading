## 跟着 input 读完一次执行

**相关路线**　[借用与所有权][r-values] · [惰性迭代][r-iter] · [错误与短路][r-errors] · [内存与 FFI][r-memory] · [测试与边界][r-tests] · [符号与库速查][lookup]

输入是 `Rust 语言\nHi\n`。暂时把注意力放在一个问题上。程序只读了一次标准输入，为什么还能依次按行、按词统计，最后又知道原文有多少字节？

先找 `fn main()`。它会调用前面定义的 `count`。Rust 允许函数定义出现在调用点之前或之后，读源码时可以按执行顺序跳转。

| 位置 | 手中有什么 | 下一步 |
|---|---|---|
| `main` 读入 | `input: String` 拥有整段 UTF-8 文本 | 把文本借给 `count` |
| `count` 统计 | `text: &str` 指向原有的 15 字节 | 产生两个短暂的迭代器，读取一次长度 |
| `count` 返回 | 一个值 `(2, 3, 15)` | 三个数字都不借用原文 |
| `main` 写出 | `lines`、`words`、`bytes` | 写出一行，返回成功或错误 |

<a id="notation"></a>

### 先认文件开头的三个符号

- `//!` 给当前模块写文档。在入口文件顶部，它描述整个二进制 crate，也就是编译成可执行程序的单元。
- `///` 给紧随其后的函数写文档。`//` 是普通注释。读者能从文档知道函数承诺什么，再从函数体旁的注释看到具体做法。
- `use std::io::{self, Write};` 可以拆成 `use std::io;` 和 `use std::io::Write;`。`::` 分隔路径，花括号合并共同前缀。这里的 `self` 指 `std::io` 模块本身。`Write` 会在程序最后一行派上用场。

**接着读**　[05 · 用模块树理解 `pub(super)` 的范围][p05-modules]

<a id="input"></a><a id="p01-input"></a>

### 1. 读入文本时，问号把错误送到哪里？

`fn main() -> io::Result<()>` 可以读成“入口函数不接收参数，完成后报告一次 IO 操作的成败”。

| 写法 | 在这一行怎么理解 |
|---|---|
| `main()` | 圆括号是空的形参列表 |
| `->` | 后面是返回类型 |
| `Result<T, E>` | 一个枚举，成功为 `Ok(T)`，失败为 `Err(E)`。`T` 和 `E` 是两种类型的占位符 |
| `io::Result<T>` | 标准库定义的类型别名，将错误类型固定为 `io::Error`，只需再指定成功值类型 |
| `io::Result<()>` | 成功值的类型是 `()`，读作单元类型，唯一的值也写成 `()`。成功时要在标准输出上看到统计值，返回给运行时的只需是 `Ok(())` |

核心表达式是 `let input = io::read_to_string(io::stdin())?;`。先从最里层往外读。

1. `io::stdin()` 取得标准输入句柄。拿到句柄时还没有读完整份数据。
2. `io::read_to_string(…)` 持续读取直到 EOF，返回 `io::Result<String>`。管道写端还开着时，程序可能停在这里等待。
3. `?` 遇到 `Ok(text)` 就取出里面的字符串。遇到 `Err(error)` 就从当前函数 `main` 提前返回错误，此时连 `input` 的绑定都没有完成。
4. `let` 绑定一个局部名字，编译器从右侧推断出 `input` 的类型为 `String`。这里可以显式写成 `let input: String = …;`。

熟悉 Go 的读者可以先想象一次显式的错误检查。这里读取函数和入口使用相同的错误类型，可以把 `?` 展开成下面的 `match`。为了直接验证结果，示例用 `as_bytes()` 提供和标准输入一样的样本字节。字节切片也实现了 `Read`，因此读取函数不用变。

```rust
use std::io;

fn main() -> io::Result<()> {
    let source = "Rust 语言\nHi\n".as_bytes();
    let input = match io::read_to_string(source) {
        Ok(text) => text,
        Err(error) => return Err(error),
    };
    assert_eq!(input.len(), 15);
    Ok(())
}
```

`match` 本身可以产生值。左边的 `Ok(text)` 是匹配并取出成功值的模式，`=>` 右边写匹配后的动作。失败分支直接退出，只有成功分支的字符串会被赋给 `input`。`assert_eq!` 是断言宏，验证左右两个值相等。后续项目碰到两种不同的错误类型时，还需考虑 `?` 所做的错误转换。

**接着读**　[03 · 数字解析和单位换算分开检查][p03-error] · [18 · 保留原始字节，把文本检查留给后续][p18-input]

<a id="borrow"></a><a id="p01-borrow"></a>

### 2. 为什么参数是 &str，调用时却写 &input？

`String` 持有可增长的 UTF-8 文本。`str` 表示 UTF-8 文本片段，通常通过 `&str` 这样的引用使用。可以把 `&str` 想成带着字节长度的一扇窗口，它可以覆盖整段文本，也可以只指向其中一部分。相比 C 的以零字节结尾的字符串，这里已有长度信息。

| 代码位置 | `&` 在做什么 |
|---|---|
| `fn count(text: &str)` | 出现在类型里，说明参数是字符串切片的共享引用 |
| `count(&input)` | 出现在表达式里，对 `input` 发起一次共享借用，得到 `&String` |
| 从调用进入函数 | 参数需要 `&str`，编译器可以把 `&String` 强制转换为 `&str`。这个过程叫解引用强制转换（deref coercion） |

这里没有复制 15 个字节。函数只需要查看文本，用 `&str` 还能让它接收字符串字面量和原文的一部分。下面的例子中，`first`、`rest` 和 `all` 都可以指向同一份数据。

```rust
let input = String::from("Rust 语言\nHi\n");
let all: &str = &input;
let (first, rest) = all.split_once('\n').unwrap();
assert_eq!(first, "Rust 语言");
assert_eq!(rest, "Hi\n");
assert_eq!(input.len(), 15);
```

`"…"` 是字符串字面量，`'\n'` 是一个 `char` 字符。`split_once` 用第一个换行符切开文本，结果类型为 `Option<(&str, &str)>`。找到时得到 `Some((前半段, 后半段))`，找不到时得到 `None`，此时调用 `unwrap()` 会 panic。这里的固定样本一定含有换行才使用 `unwrap()` 取出元组。处理任意输入时要覆盖没有换行的情况。

**这里为什么看不到生命周期标注？** `fn count(text: &str)` 中的引用仍有生命周期。把省略的参数写出来就是 `fn count<'a>(text: &'a str)`，两种写法的返回类型仍为 `(usize, usize, usize)`。`'a` 给一次借用的有效范围取名。三个数都不含引用，调用者即便在统计后释放原文也能继续用结果。下一篇搜索程序要返回原文中的行切片，才需要重点讨论输出与输入之间的借用关系。

**接着读**　[02 · 命中行仍借用整份原文][p02-borrow]

<a id="iter"></a><a id="p01-iter"></a>

### 3. count() 到底消耗了什么？

文件里有两个同名的 `count`。`count(&input)` 调用我们定义的函数，`text.lines().count()` 通过点号调用标准库 `Iterator` 这个 trait 提供的方法。trait 描述类型能够提供的行为。`Iterator` 在 Rust 默认导入的常用名字集合（prelude）里，因此这里没有另写 `use`。

把 `let lines = text.lines().count();` 拆开，可以看到每一步的类型。

```rust
let input = String::from("Rust 语言\nHi\n");
let text: &str = &input;
let iter: std::str::Lines<'_> = text.lines();
let lines: usize = iter.count();
assert_eq!(lines, 2);
// 此时 iter 已被 count 消费，仍能从 text 创建新的迭代器。
let words: usize = text.split_whitespace().count();
assert_eq!(words, 3);
```

`Lines<'_>` 中的 `'_` 表示由编译器推断借用的生命周期。`Iterator::count` 的接收者写作 `self`，即按值取得迭代器。它消费的是这一次遍历的状态。迭代器只借用了原文，原文始终归 `main` 里的 `input` 所有。

再用熟悉的循环观察按词统计的行为。这里展示相同的计数逻辑，标准库可以自行优化实现。

```rust
let text = "Rust 语言\nHi\n";
let mut words = 0usize;
for word in text.split_whitespace() {
    // 本次 word 是指向原文的 &str，依次为 "Rust"、"语言"、"Hi"。
    assert!(!word.is_empty());
    words += 1;
}
assert_eq!(words, text.split_whitespace().count());
```

`assert!` 要求传入的条件为真，括号里的 `!word.is_empty()` 用前缀 `!` 对布尔值取反。两个感叹号在不同位置有不同含义。`let mut` 允许修改绑定，`0usize` 用数字后缀指定类型。`for` 依次取出元素，循环结束时总数是 3。`.count()` 把这段常用的计数过程封装起来。创建迭代器时不用先生成一份装有所有词的向量。

| 统计表达式 | 观察到的内容 | 结果 |
|---|---|---:|
| `text.lines().count()` | `"Rust 语言"`、`"Hi"` | 2 |
| `text.split_whitespace().count()` | `"Rust"`、`"语言"`、`"Hi"` | 3 |
| `text.len()` | 直接读取已有的字节长度，包含两个换行符 | 15 |

原文里有 4 个 ASCII 字母、1 个空格、2 个各占 3 字节的汉字、2 个换行和另 2 个 ASCII 字母。仅统计这一步有两次线性遍历，第三项长度查询为常数时间。若按行处理超大文件，可以减小内存需求，但需要重新安排缓冲区和错误处理。

**接着读**　[02 · 修改计数器的闭包为什么仍能过滤][p02-fn-traits]

<a id="tuple"></a>

### 4. 末尾为什么没有分号？三个数又是怎么拆开的？

`(lines, words, text.len())` 构造一个元组。它恰好是函数体最后的表达式，整个代码块因此产生这个值。加上分号会丢弃元组，让块的结果变成 `()`，与声明的返回类型不符。

`usize` 是与目标平台指针宽度相同的无符号整数。标准库在这里用它表示计数与长度。返回的三个数合在一起是**一个值**，可以先保存在单个变量里，再按位置拆开。

```rust
let stats = {
    let text = "Rust 语言\nHi\n";
    (text.lines().count(), text.split_whitespace().count(), text.len())
};
assert_eq!(stats.2, 15);
let (lines, words, bytes) = stats;
assert_eq!((lines, words, bytes), (2, 3, 15));
```

`stats.2` 取从零开始的第三项。`let (lines, words, bytes) = stats;` 左边是模式，右边是值。与 Go 的多返回值写法相比，这里可以直接把结果作为完整元组交给另一个函数。

注意代码块有两层标点。元组后面没有分号，值才能传出内部的块。右花括号之后的分号结束的是外层 `let stats = …;` 语句。

**接着读**　[08 · 从提取器中拆出请求数据][p08-extract] · [19 · 字段借用结束后才能清空槽位][p19-slot]

<a id="output"></a><a id="p01-output"></a>

### 5. 没写 return，程序怎样报告成败？

`let mut out = io::stdout().lock();` 取得标准输出锁的守卫。写入方法要可变借用这个守卫，所以这里需要 `mut`。离开作用域时守卫会被销毁，锁也随之释放。这种让值的生命周期管理资源的写法称为 RAII。

`writeln!(out, "{lines} {words} {bytes}")` 里的 `!` 表示宏调用。`out` 指定目标，格式字符串直接引用三个同名变量，宏补一个换行。开头的 `use std::io::Write` 将写入所需的 trait 引入作用域，使宏展开后的方法调用能够找到它。

| 写法 | 成功时 | 写入返回错误时 |
|---|---|---|
| `println!(…)` | 写到标准输出，表达式的值为 `()` | 发生 panic |
| `writeln!(out, …)` | 在这个目标上得到 `Ok(())` | 得到 `Err(io::Error)` |

实际代码把 `writeln!` 放在 `main` 尾部，没有分号。写入操作得到的 `io::Result<()>` 正好就是入口函数要交给运行时的值。因此输入错误经 `?` 提前返回，写入错误经尾表达式返回，二者都能让程序以失败状态退出。

**接着读**　[03 · `Display` 怎样把时长写给格式化器][p03-display]

<a id="process-test"></a>

### 从测试反看功能约定

第一次打开 `tests/cli.rs` 时，可以先认这几种用在测试里的写法。

| 写法 | 在测试中承担的工作 |
|---|---|
| `#[test]` | 属性，标记要由测试框架发现和调用的函数 |
| `env!("CARGO_BIN_EXE_textstat")` | 编译测试时从 Cargo 提供的环境变量取得可执行文件路径 |
| `include_str!(…)` | 编译时把样本文件读入程序。换行符也会保留下来，因此同一份样本同时约束文档和测试 |
| `&[u8]` 和 `b"…"` | 分别表示字节切片的共享引用与字节串字面量。测试可以借此提供无效的 UTF-8 |
| `child.stdin.take()` | 从 `Option` 中取出管道写端，原处留下 `None`。写端现在由内部代码块持有，块结束时关闭 |
| `.expect(…)` | 准备测试所需资源。如果缺失或操作失败，带消息终止当前测试，便于与被测程序的错误区分 |

`tests/cli.rs` 由 Cargo 单独编译成集成测试。测试框架运行带 `#[test]` 的函数，每一次 `run` 又启动一个真正的 `textstat` 子进程。跟着 `check("Hi", "1 1 2\n")` 看一下两边怎么配合。

1. `"Hi".as_bytes()` 借出字节 `[72, 105]`。`Command::new` 配置命令，`spawn()` 才启动进程，成功时交回 `Child`。
2. `child.stdin` 的类型是 `Option<ChildStdin>`。`Some` 表示有写端，`None` 表示没有。直接移出这个字段会让 `child` 只剩一部分，后面无法再按值交出整个 `child`。`take()` 在取走原值的同时补回 `None`，所以 `child` 仍然完整。
3. 内层花括号控制写端的析构时机。`write_all` 发完两个字节，离开块时写端关闭。子进程读到 EOF，统计最后一行，写出结果。若把取出的写端一直留到等待结束，父进程就可能等子进程退出，子进程却还在等 EOF。
4. `wait_with_output()` 消耗 `Child`，返回 `io::Result<Output>`。`Ok(output)` 只表示成功收集了进程结果。还要看 `output.status.success()`，再分别比较 `stdout` 和 `stderr` 两个 `Vec<u8>`，才能判断程序是否按约定工作。

这里有两种同名的 `expect`。`spawn().expect(…)` 从 `Result` 取出进程句柄，`take().expect(…)` 从 `Option` 取出管道写端。测试在准备条件不成立时立即失败，命令行入口则用 `?` 把可预期的读写错误交给调用者。

有一个用例先写入一行合法文本，再追加非法字节 `0xff`。如果程序已经打印了第一行的统计结果，就违反了“完整读入成功后才输出”的约定。这个用例把第一节的 `?` 与最终可观察到的行为连了起来。

**接着读**　[02 · 内容一样，怎么确认切片来自原文][p02-tests] · [05 · 模块内测试能直接构造哪些输入][p05-testing]

**核对依据**　[读取标准输入](https://doc.rust-lang.org/std/io/fn.read_to_string.html) · [String 的解引用转换](https://doc.rust-lang.org/std/string/struct.String.html#deref) · [字符串切片方法](https://doc.rust-lang.org/std/primitive.str.html) · [Iterator::count](https://doc.rust-lang.org/std/iter/trait.Iterator.html#method.count) · [io::Result](https://doc.rust-lang.org/std/io/type.Result.html) · [writeln!](https://doc.rust-lang.org/std/macro.writeln.html) · [println!](https://doc.rust-lang.org/std/macro.println.html)

[lookup]: ../../READING.md#lookup
[p02-borrow]: ../02-minigrep/GUIDE.md#borrow
[p02-fn-traits]: ../02-minigrep/GUIDE.md#fn-traits
[p02-tests]: ../02-minigrep/GUIDE.md#tests
[p03-display]: ../03-spanfmt/GUIDE.md#display
[p03-error]: ../03-spanfmt/GUIDE.md#error
[p05-modules]: ../05-slowlog/GUIDE.md#modules
[p05-testing]: ../05-slowlog/GUIDE.md#testing
[p08-extract]: ../08-kvserve/GUIDE.md#extract
[p18-input]: ../18-rust-ffi/GUIDE.md#input
[p19-slot]: ../19-mini-executor/GUIDE.md#slot
[r-errors]: ../../READING.md#r-errors
[r-iter]: ../../READING.md#r-iter
[r-memory]: ../../READING.md#r-memory
[r-tests]: ../../READING.md#r-tests
[r-values]: ../../READING.md#r-values
