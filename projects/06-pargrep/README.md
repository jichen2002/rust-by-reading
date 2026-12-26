# 06 · pargrep　一组工作线程，按原顺序输出

`pargrep` 在多个 UTF-8 文件中搜索同一个字面子串。每个文件交给一条工作线程处理，主线程按命令行里的文件顺序输出命中行。即使一个文件打不开，后面的文件也会得到处理。

[中文导读](GUIDE.md) · [命令行与搜索](src/main.rs) · [线程池](src/pool.rs) · [命令行测试](tests/cli.rs)

**跨篇阅读**　[借用与所有权](../../READING.md#r-values) · [闭包捕获](../../READING.md#r-closures) · [线程与关闭](../../READING.md#r-threads) · [任务与所有权](../../READING.md#r-tasks) · [并发限制](../../READING.md#r-limits) · [知识速查](../../READING.md#lookup)

## 看两份日志

[api.txt](fixtures/api.txt) 有四行。

```text
INFO ready
ERROR 登录超时
WARN retry
ERROR storage full
```

[db.txt](fixtures/db.txt) 有两行。

```text
ERROR connection refused
INFO reconnected
```

从仓库根目录运行。`--` 后面依次是工作线程数、查询词和路径列表。

```sh
cargo run -q -p pargrep -- 2 ERROR projects/06-pargrep/fixtures/api.txt projects/06-pargrep/fixtures/db.txt
```

标准输出如下，标准错误为空，进程成功退出。

```text
projects/06-pargrep/fixtures/api.txt:2:ERROR 登录超时
projects/06-pargrep/fixtures/api.txt:4:ERROR storage full
projects/06-pargrep/fixtures/db.txt:1:ERROR connection refused
```

每条记录的三个字段分别是路径、从 1 开始的原文件行号和完整行内容。`db.txt` 即使先读完，也排在 `api.txt` 之后。把线程数改成 `1`，输出仍然相同。

## 如果第一份文件打不开

```sh
cargo run -q -p pargrep -- 1 ERROR projects/06-pargrep/fixtures/missing.txt projects/06-pargrep/fixtures/db.txt
```

程序最终以失败状态退出。标准输出保留第二份文件的结果。

```text
projects/06-pargrep/fixtures/db.txt:1:ERROR connection refused
```

标准错误在 Linux 上可能是下面这样。系统的报错文字因平台而异。两个输出流被终端合并显示时，行间相对顺序还会受到缓冲影响。

```text
pargrep: projects/06-pargrep/fixtures/missing.txt: No such file or directory (os error 2)
```

## 参数和边界

`pargrep <线程数> <查询词> <文件路径>...`

| 条件 | 结果 |
|---|---|
| 工作线程数 | 接受 1 至 64。零条线程无法消费队列，上限用于避免误开过多系统线程。线程数可以超过文件数 |
| 查询词 | UTF-8 字面子串，区分大小写。`''` 匹配所有实际行，`.` 只匹配点号。带空格的参数需要 shell 引号 |
| 文件路径 | 至少一条，按传入顺序保留重复项。用系统原生路径打开文件，显示时不合法的 UTF-8 可能变成替换字符 |
| 行边界 | 沿用 [str::lines](https://doc.rust-lang.org/std/primitive.str.html#method.lines) 的 LF 和 CRLF 规则。每个命中行只输出一次，输出补一个 LF |
| 没有命中 | 空文件和无匹配文件都没有输出。所有文件均成功读取时正常退出 |
| 文件打开、读取或解码失败 | 此文件没有部分输出，标准错误标明路径。读完其余报告后以失败状态退出 |
| 参数有误或工作线程创建失败 | 在提交搜索任务前报告错误并失败退出 |
| 通道断开或输出失败 | 提前结束提交或输出，已写出的内容可能可见。线程池关闭时仍会等待存活的工作线程退出 |

一个文件对应一个任务，单个大文件不会分给多条线程。每个任务先读完整份文件，再复制命中行。工作线程数限定了同时读取的文件数，队列和等待输出的命中行仍可能随输入增长。适用于有限数量、能读到结尾的普通文件。

## 跟着一条任务读

1. [把路径交给闭包](GUIDE.md#tasks)　`PathBuf` 随任务移动，`Arc<str>` 让各个任务共享查询词。
2. [捕获和调用](GUIDE.md#capture)　同样写 `move ||`，为什么有的闭包能反复调用，有的调用后就被消耗了？
3. [三种 static 写法](GUIDE.md#static)　对照可编译示例和借用反例，解释局部创建的 `String` 如何满足 `'static`。
4. [任务装箱](GUIDE.md#job)　从 `submit<F, T>` 的两种类型走到队列中的 `Box<dyn FnOnce() + Send + 'static>`。
5. [锁的作用域](GUIDE.md#queue)　取任务时持锁，执行任务前释放。中文注释集中在 [pool.rs](src/pool.rs)。
6. [按序输出](GUIDE.md#order) 与 [退出](GUIDE.md#shutdown)　为什么一个文件失败后其他文件还能继续？为什么先释放发送端再等待线程？

在仓库根目录运行 `cargo test -p pargrep --locked`。单元测试用通道控制任务先后，集成测试启动真正的程序，核对输出、诊断和退出状态。
