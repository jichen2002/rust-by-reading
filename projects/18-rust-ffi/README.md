# 18 · rust-ffi　让 Rust 和 C 统计同一段文本

复用 [01 的输入](../01-textstat/fixtures/mixed.txt)。这次把同一段字节交给两种语言，C 统计逻辑行，Rust 校验 UTF-8 并统计 Unicode 标量值。程序还给出原始字节数。

[中文导读](GUIDE.md) · [Rust 接口](src/lib.rs) · [头文件](c/measure.h) · [C 实现](c/measure.c) · [构建脚本](build.rs) · [命令行](src/main.rs) · [进程测试](tests/cli.rs)

**跨篇阅读**　[内存与 FFI](../../READING.md#r-memory) · [知识速查](../../READING.md#lookup)

## 输入和输出

构建需要本机可用的 C 编译工具链，例如 Linux 上的 GCC 和归档工具。无需手动生成静态库。从仓库根目录运行以下命令。

```sh
cargo run -q -p rust-ffi < projects/18-rust-ffi/fixtures/mixed.txt
```

[输入](fixtures/mixed.txt) 含末尾换行，内容为 `Rust 语言\nHi\n`。标准输出为一行，程序成功退出。

```text
lines=2 scalars=11 bytes=15
```

两行各有一个换行符。第一个数字与第 01 篇相同。中间的数字包含空格和换行，每个汉字只算一个标量值。最后一项按 UTF-8 实际字节数统计。

## 二进制边界

在 Bash 中运行 `printf 'a\0b' | cargo run -q -p rust-ffi`，结果为 `lines=1 scalars=3 bytes=3`。长度由调用方传递，内嵌的零字节不会截断输入。空输入三个计数都是 0。CRLF 只换一次行，但计入两个标量值。未以 LF 结尾的非空末行也会计数。

运行 `printf '\377' | cargo run -q -p rust-ffi`，C 收到 Rust 返回的状态码 2 并原样传回。命令失败退出，标准输出为空，标准错误包含 `输入不是合法的 UTF-8`。IO 失败同样通过命令行返回。

这是同一个进程中的同步调用。命令行将输入全部读入内存，两边都不会保留指针。接口只用于遵守[头文件约定](c/measure.h)的调用者，无法通过非空检查识别悬垂地址。

运行 `cargo test -p rust-ffi --locked` 可验证成功和失败时的输出、空指针分支及不同的换行方式。阅读顺序为 [原始字节与编码检查](GUIDE.md#input)、[布局与调用约定](GUIDE.md#abi)、[裸指针](GUIDE.md#safety)与[输出初始化](GUIDE.md#uninit)、[链接](GUIDE.md#build)。
