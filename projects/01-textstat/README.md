# 01 · textstat　同一份文本，三项统计

`textstat` 从标准输入读取 UTF-8 文本，直到输入结束（EOF）。成功时打印一行，三个十进制整数从左到右是**行数、词数、字节数**，以单个空格分隔。

[精读 main.rs](src/main.rs) · [中文导读](GUIDE.md) · [样例文件](fixtures/mixed.txt) · [命令行测试](tests/cli.rs)

**跨篇阅读**　[借用与所有权](../../READING.md#r-values) · [惰性迭代](../../READING.md#r-iter) · [错误与短路](../../READING.md#r-errors) · [内存与 FFI](../../READING.md#r-memory) · [测试与边界](../../READING.md#r-tests) · [知识速查](../../READING.md#lookup)

## 看一次实际输入

在仓库根目录用 Bash、zsh 或其他兼容的 shell 运行以下命令。`printf` 让最后一个换行符也清晰可见。

```sh
printf 'Rust 语言\nHi\n' | cargo run --quiet -p textstat
```

```text
2 3 15
```

| 内容 | 行 | 词 | UTF-8 字节 |
|---|---:|---:|---:|
| `Rust 语言\n` | 1 | 2 | 4 + 1 + 6 + 1 = 12 |
| `Hi\n` | 1 | 1 | 2 + 1 = 3 |
| 合计 | **2** | **3** | **15** |

也可以把文件重定向给程序。`textstat` 只读标准输入，文件名由 shell 处理。直接在交互式终端启动会等待输入结束，在常见的 Unix 终端里可以在空行按 Ctrl+D。

```sh
cargo run --quiet -p textstat < projects/01-textstat/fixtures/mixed.txt
```

## 三个数字分别怎么算

- **行数**沿用 [str::lines](https://doc.rust-lang.org/std/primitive.str.html#method.lines)。LF 和 CRLF 都能结束一行，末行即使没有换行也计入。末尾的换行符不会额外产生一行。传统 `wc -l` 统计换行符数量，所以 `Hi` 这个没有换行的输入会给出不同结果。
- **词数**沿用 [str::split_whitespace](https://doc.rust-lang.org/std/primitive.str.html#method.split_whitespace)。按 Unicode 空白切分，忽略首尾空白和连续分隔符。标点不会自动断词，中文也不做自然语言分词。
- **字节数**沿用 [str::len](https://doc.rust-lang.org/std/primitive.str.html#method.len)。保留所有空白和换行字节。统计单位是 UTF-8 字节，一个汉字或 emoji 可能占多个字节。

下表用 Rust 转义写法显示不可见字符。`\u{3000}` 代表一个全角空格，双引号不属于输入。

| 输入 | 标准输出（省略结尾 LF） | 关键区别 |
|---|---|---|
| `""` | `0 0 0` | 没有文本 |
| `"\n"` | `1 0 1` | 有一行，内容为空 |
| `"Hi"` | `1 1 2` | 没有末尾换行 |
| `"a\n\n"` | `2 1 3` | 第二行为空 |
| `"a\r\nb\r\n"` | `2 2 6` | CRLF 是一个行结束符，包含两个字节 |
| `"a\rb"` | `1 2 3` | 单独的 CR 能分词，不能分行 |
| `"a\u{3000}b"` | `1 2 5` | 全角空格占三个字节 |
| `"你好，世界"` | `1 1 15` | 中文逗号也属于这个词 |

## 出错时会怎样

输入读取失败或包含非法 UTF-8 时，程序不会输出部分统计值。读取或写入返回错误时，`main` 将错误交给 Rust 运行时，在标准错误流报告并以失败状态退出。错误文字可能随平台或工具链变化。

整个输入先读入一个 `String`。按行和按词各扫描一次，获取字节长度不需要再扫描。对于 n 个输入字节，时间和持有输入所需空间都是 O(n)。适合一次读完的小文件和有终点的管道。对于无界日志流，必须换一种读取方式。

## 从哪里开始读

1. 在 [main.rs](src/main.rs) 找到 `main`，沿着 `input` 看[输入成功和失败两条路径](GUIDE.md#input)。
2. 进入 `count`，观察[统计函数如何借用输入](GUIDE.md#borrow)，[哪个值被 `.count()` 消耗](GUIDE.md#iter)。
3. 回到 `main`，看[元组如何拆成三个变量](GUIDE.md#tuple)，[写入的结果如何成为进程的返回值](GUIDE.md#output)。
4. [中文导读](GUIDE.md) 逐步解释上述语法。[tests/cli.rs](tests/cli.rs) 通过[子进程和管道](GUIDE.md#process-test)核对输出、诊断和退出状态。

在根目录运行 `cargo test -p textstat --locked` 即可复现全部测试。
