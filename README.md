# 读项目学 Rust

面向已经用 C 或 Go 写过程序、想读懂 Rust 源码的读者。每一篇都从一个能独立运行的小程序出发，沿着一份输入走到输出。遇到新的语法，就在使用它的地方解释类型、所有权和执行时机。

## 第一篇　textstat

把两行文本 `Rust 语言\nHi\n`（含末尾换行）送进程序，得到 `2 3 15`。为什么两次调用 `.count()` 之后原文仍然可用？第三个数字为什么可以直接读出来？

[看输入与输出](projects/01-textstat/README.md) · [读带中文注释的 main.rs](projects/01-textstat/src/main.rs) · [跟着变量读源码](projects/01-textstat/GUIDE.md) · [看边界测试](projects/01-textstat/tests/cli.rs)

| 从这个问题进入 | 阅读位置 |
|---|---|
| `io::Result<()>` 里的两层括号怎么读？`?` 会从哪里返回？ | [输入与错误传播](projects/01-textstat/GUIDE.md#input) |
| `&input` 的类型是 `&String`，为什么可以传给 `&str`？ | [所有权与借用](projects/01-textstat/GUIDE.md#borrow) |
| `count` 是函数，`.count()` 又是谁的方法？ | [迭代器与消费](projects/01-textstat/GUIDE.md#iter) |
| 为什么省略末尾的分号？`let (a, b, c)` 是什么语法？ | [尾表达式与解构](projects/01-textstat/GUIDE.md#tuple) |
| `writeln!` 为什么带有感叹号，为什么要导入 `Write`？ | [写出结果](projects/01-textstat/GUIDE.md#output) |

## 运行与阅读

在 GitHub 上可以直接阅读全部内容。本地运行需要支持 Rust 2024 edition 的稳定版 Rust。以下命令从仓库根目录执行。

```sh
cargo run --quiet -p textstat < projects/01-textstat/fixtures/mixed.txt
cargo test --workspace --locked
```

仓库使用 Cargo workspace。每个项目在 `projects/` 下有自己的 `Cargo.toml` 和入口。上面的 `-p textstat` 选择要运行的包。01–04 和 06 只依赖标准库。05 引入 clap、serde 和 serde_json。07 使用 Tokio 与 reqwest，在本机演示 HTTP 并发检查。首次编译含第三方依赖的包时，Cargo 会按仓库中的 `Cargo.lock` 下载依赖。

安装 [mdBook](https://rust-lang.github.io/mdBook/guide/installation.html) 后可运行 `mdbook build`，用浏览器打开 `target/book/index.html`，在同一页对照源码与讲解。`mdbook test` 检查能独立编译的 Rust 示例。依赖同包其他模块或外部 crate 的完整源码由 Cargo 在工作区内编译测试。

## 阅读路线与概念索引

| 程序与运行示例 | 做什么 | 沿源码读 | 重点概念 |
|---|---|---|---|
| [01 · textstat](projects/01-textstat/) | 同一份文本，三项统计 | [导读](projects/01-textstat/GUIDE.md) · [源码](projects/01-textstat/src/) | [借用](projects/01-textstat/GUIDE.md#borrow) · [迭代器](projects/01-textstat/GUIDE.md#iter) · [表达式与解构](projects/01-textstat/GUIDE.md#tuple) |
| [02 · minigrep](projects/02-minigrep/) | `loop`、`iter`、`lazy` 三种行搜索 | [导读](projects/02-minigrep/GUIDE.md) · [源码](projects/02-minigrep/src/) | [生命周期](projects/02-minigrep/GUIDE.md#borrow) · [闭包与 `&&str`](projects/02-minigrep/GUIDE.md#filter) · [惰性求值](projects/02-minigrep/GUIDE.md#lazy) · [作用域正反例](projects/02-minigrep/GUIDE.md#scope) |
| [03 · spanfmt](projects/03-spanfmt/) | `90s` 规范化为 `1m 30s` | [导读](projects/03-spanfmt/GUIDE.md) · [源码](projects/03-spanfmt/src/) | [trait 与关联类型](projects/03-spanfmt/GUIDE.md#parse) · [穷尽匹配](projects/03-spanfmt/GUIDE.md#error) · [格式化](projects/03-spanfmt/GUIDE.md#display) |
| [04 · tail](projects/04-tail/) | 从文件或管道保留末尾 N 行 | [导读](projects/04-tail/GUIDE.md) · [源码](projects/04-tail/src/) | [泛型与 where](projects/04-tail/GUIDE.md#generic) · [复用缓冲区](projects/04-tail/GUIDE.md#buffer) · [三种遍历](projects/04-tail/GUIDE.md#iter) |
| [05 · slowlog](projects/05-slowlog/) | 按路由查询最慢请求 | [导读](projects/05-slowlog/GUIDE.md) · [源码](projects/05-slowlog/src/) | [派生宏](projects/05-slowlog/GUIDE.md#derive) · [错误传播](projects/05-slowlog/GUIDE.md#map) · [查询](projects/05-slowlog/GUIDE.md#query) · [函数式组合](projects/05-slowlog/GUIDE.md#fold) |
| [06 · pargrep](projects/06-pargrep/) | 用固定数量的线程搜索多个文件 | [导读](projects/06-pargrep/GUIDE.md) · [源码](projects/06-pargrep/src/) | [闭包](projects/06-pargrep/GUIDE.md#capture) · [`'static`](projects/06-pargrep/GUIDE.md#static) · [动态分发](projects/06-pargrep/GUIDE.md#job) · [退出](projects/06-pargrep/GUIDE.md#shutdown) |
| [07 · httpcheck](projects/07-httpcheck/) | 并发检查 HTTP 服务 | [导读](projects/07-httpcheck/GUIDE.md) · [源码](projects/07-httpcheck/src/) | [Future 与 .await](projects/07-httpcheck/GUIDE.md#future) · [任务](projects/07-httpcheck/GUIDE.md#tasks) · [并发上限](projects/07-httpcheck/GUIDE.md#limit) · [取消](projects/07-httpcheck/GUIDE.md#cancel) |
| 08 · kvserve | 提供可恢复的 HTTP 键值存储 | 规划中 | |

编写和维护要求见 [AGENTS.md](AGENTS.md)。
