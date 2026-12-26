# 04 · tail　用泛型窗口保留最后 N 行

从一个 UTF-8 文件或标准输入读到末尾，按原顺序输出最后 N 行。程序按行读取，不需要先把整份输入存入内存。

[入口](src/main.rs) · [窗口和读写函数](src/lib.rs) · [中文导读](GUIDE.md) · [窗口测试](tests/window.rs) · [进程测试](tests/cli.rs)

**跨篇阅读**　[借用与所有权](../../READING.md#r-values) · [惰性迭代](../../READING.md#r-iter) · [泛型与关联类型](../../READING.md#r-types) · [静态与动态分发](../../READING.md#r-dispatch) · [同步与异步 IO](../../READING.md#r-network) · [知识速查](../../READING.md#lookup)

## 从文件读取

[events.txt](fixtures/events.txt) 里有五行。

```text
08:00 启动
08:01 建立连接
08:02 收到请求
08:03 写入日志
08:04 关闭连接
```

在仓库根目录执行 `cargo run -q -p tail -- 2 projects/04-tail/fixtures/events.txt`。标准输出为最后两行。

```text
08:03 写入日志
08:04 关闭连接
```

## 从管道读取

省略路径就从标准输入读取。`printf 'a\nb\nc' | cargo run -q -p tail -- 2` 输出字节 `b\nc`，最后一个字符是 `c`。它会等待输入结束，适合会关闭的管道。没有持续跟随文件的模式。

## 边界和失败

- `tail <非负行数> [文件路径]` 只接受十进制 ASCII 数字，行数要能放进当前平台的 `usize`。路径按原样使用，包括名为 `-` 的文件。
- N 为 0 时不读取内容。若传了路径，仍会先尝试打开文件。输入不足 N 行就全部输出，空输入不产生任何字节。
- LF 分隔行，空行也计数。原有 LF、CRLF、没有换行的末行都保留。文件恰好以 LF 结束时，不凭空添加一行。
- 参数错误、无法打开文件、读取失败、非 UTF-8、写出或刷新失败都会报告错误并以失败状态退出。读取阶段失败时没有输出，写出阶段失败时可能已经输出部分内容。
- 窗口中最多保留 N 行，此外还有读取中的一行和 IO 缓冲区。单行可以很大，旧字符串还可能保留曾经使用过的容量。N 限制行数，内存没有固定字节上限。

`cargo test -p tail --locked` 同时验证真实管道和内存输入。阅读时可以从 [输入为什么不同](GUIDE.md#generic)、[旧行去了哪里](GUIDE.md#buffer) 或 [三种遍历](GUIDE.md#iter) 直接进入。测试还可以[替换读取器和写入器](GUIDE.md#io-test)，在内存中观察错误如何传出。
