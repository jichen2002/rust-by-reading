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

仓库使用 Cargo workspace。每个项目在 `projects/` 下有自己的 `Cargo.toml` 和入口。上面的 `-p textstat` 选择要运行的包。第一篇仅依赖标准库。

安装 [mdBook](https://rust-lang.github.io/mdBook/guide/installation.html) 后可运行 `mdbook build`，用浏览器打开 `target/book/index.html`，在同一页查看完整程序和讲解。`mdbook test` 会检查书中的 Rust 示例。

## 阅读路线

| 阶段 | 内容 | 进度 |
|---|---|---|
| 01 | `textstat`　从表达式、借用和迭代器读懂一个命令行程序 | [已发布](projects/01-textstat/) |
| 02–04 | `minigrep`、`spanfmt`、`tail`　生命周期、trait、泛型和标准库接口 | 规划中 |
| 05–06 | `slowlog`、`pargrep`　函数式组合、错误处理、闭包和线程 | 规划中 |
| 07–08 | `httpcheck`、`kvserve`　异步任务、HTTP 与持久化服务 | 规划中 |

编写和维护要求见 [AGENTS.md](AGENTS.md)。
