# 读项目学 Rust

面向已经用 C 或 Go 写过程序、想读懂 Rust 源码的读者。每一篇都从一个能独立运行的小程序出发，沿着一份输入走到输出。遇到新的语法，就在使用它的地方解释类型、所有权和执行时机。

全书共 23 个项目，可以按三个阶段阅读。01–08 从命令行走到 HTTP 服务，09–18 拆开常用组件，19–23 跟踪异步任务从创建到完成的过程。

每个项目都给出一份输入、精确输出、带中文注释的源码和一条失败路径。**只读即可**。点程序名看它做什么，点「导读」沿着一次执行看变量如何变化，点「源码」直接进入实现。

**换一种读法**　[从一个问题出发，跨篇对照](READING.md) · [按语法、标准库和第三方库查讲解](READING.md#lookup)

## 第一阶段　从八个应用读懂基础语法

| 程序与运行示例 | 做什么 | 沿源码读 | 重点概念 |
|---|---|---|---|
| [01 · textstat](projects/01-textstat/) | 同一份文本，三项统计 | [导读](projects/01-textstat/GUIDE.md) · [源码](projects/01-textstat/src/) | [借用](projects/01-textstat/GUIDE.md#borrow) · [迭代器](projects/01-textstat/GUIDE.md#iter) · [表达式与解构](projects/01-textstat/GUIDE.md#tuple) |
| [02 · minigrep](projects/02-minigrep/) | `loop`、`iter`、`lazy` 三种行搜索 | [导读](projects/02-minigrep/GUIDE.md) · [源码](projects/02-minigrep/src/) | [生命周期](projects/02-minigrep/GUIDE.md#borrow) · [闭包与 `&&str`](projects/02-minigrep/GUIDE.md#filter) · [惰性求值](projects/02-minigrep/GUIDE.md#lazy) · [作用域正反例](projects/02-minigrep/GUIDE.md#scope) |
| [03 · spanfmt](projects/03-spanfmt/) | `90s` 规范化为 `1m 30s` | [导读](projects/03-spanfmt/GUIDE.md) · [源码](projects/03-spanfmt/src/) | [trait 与关联类型](projects/03-spanfmt/GUIDE.md#inference) · [穷尽匹配](projects/03-spanfmt/GUIDE.md#error) · [格式化](projects/03-spanfmt/GUIDE.md#display) |
| [04 · tail](projects/04-tail/) | 从文件或管道保留末尾 N 行 | [导读](projects/04-tail/GUIDE.md) · [源码](projects/04-tail/src/) | [泛型与 where](projects/04-tail/GUIDE.md#generic) · [复用缓冲区](projects/04-tail/GUIDE.md#buffer) · [三种遍历](projects/04-tail/GUIDE.md#iter) |
| [05 · slowlog](projects/05-slowlog/) | 按路由查询最慢请求 | [导读](projects/05-slowlog/GUIDE.md) · [源码](projects/05-slowlog/src/) | [派生宏](projects/05-slowlog/GUIDE.md#derive) · [错误传播](projects/05-slowlog/GUIDE.md#map) · [查询](projects/05-slowlog/GUIDE.md#query) · [函数式组合](projects/05-slowlog/GUIDE.md#fold) |
| [06 · pargrep](projects/06-pargrep/) | 用固定数量的线程搜索多个文件 | [导读](projects/06-pargrep/GUIDE.md) · [源码](projects/06-pargrep/src/) | [闭包](projects/06-pargrep/GUIDE.md#capture) · [`'static`](projects/06-pargrep/GUIDE.md#static) · [动态分发](projects/06-pargrep/GUIDE.md#job) · [退出](projects/06-pargrep/GUIDE.md#shutdown) |
| [07 · httpcheck](projects/07-httpcheck/) | 并发检查 HTTP 服务 | [导读](projects/07-httpcheck/GUIDE.md) · [源码](projects/07-httpcheck/src/) | [Future 与 .await](projects/07-httpcheck/GUIDE.md#future) · [任务](projects/07-httpcheck/GUIDE.md#tasks) · [并发上限](projects/07-httpcheck/GUIDE.md#limit) · [取消](projects/07-httpcheck/GUIDE.md#cancel) |
| [08 · kvserve](projects/08-kvserve/) | 提供可恢复的 HTTP 键值存储 | [导读](projects/08-kvserve/GUIDE.md) · [源码](projects/08-kvserve/src/) | [所有权](projects/08-kvserve/GUIDE.md#memory) · [日志重放](projects/08-kvserve/GUIDE.md#replay) · [Axum 与通道](projects/08-kvserve/GUIDE.md#http) · [关闭](projects/08-kvserve/GUIDE.md#shutdown) |

## 第二阶段　从组件读懂 Rust 的抽象机制

| 程序与运行示例 | 做什么 | 沿源码读 | 重点概念 |
|---|---|---|---|
| [09 · lru-cache](projects/09-lru-cache/) | 小容量 LRU 缓存 | [导读](projects/09-lru-cache/GUIDE.md) · [源码](projects/09-lru-cache/src/) | [泛型约束](projects/09-lru-cache/GUIDE.md#bounds) · [Borrow 与 ?Sized](projects/09-lru-cache/GUIDE.md#borrow) · [字段借用](projects/09-lru-cache/GUIDE.md#fields) |
| [10 · treefs](projects/10-treefs/) | 内存文件系统 | [导读](projects/10-treefs/GUIDE.md) · [源码](projects/10-treefs/src/) | [Rc 与 Weak](projects/10-treefs/GUIDE.md#owners) · [RefCell](projects/10-treefs/GUIDE.md#borrow) · [作用域](projects/10-treefs/GUIDE.md#walk) |
| [11 · iterkit](projects/11-iterkit/) | 实现惰性迭代器适配器 | [导读](projects/11-iterkit/GUIDE.md) · [源码](projects/11-iterkit/src/) | [关联类型](projects/11-iterkit/GUIDE.md#item) · [自定义 next](projects/11-iterkit/GUIDE.md#next) · [惰性消费](projects/11-iterkit/GUIDE.md#lazy) |
| [12 · middleware](projects/12-middleware/) | 同步服务中间件 | [导读](projects/12-middleware/GUIDE.md) · [源码](projects/12-middleware/src/) | [组合](projects/12-middleware/GUIDE.md#layers) · [关联类型](projects/12-middleware/GUIDE.md#associated) · [HRTB](projects/12-middleware/GUIDE.md#hrtb) · [动态分发](projects/12-middleware/GUIDE.md#dispatch) |
| [13 · logmacro](projects/13-logmacro/) | 结构化日志宏 | [导读](projects/13-logmacro/GUIDE.md) · [源码](projects/13-logmacro/src/) | [宏匹配](projects/13-logmacro/GUIDE.md#match) · [展开](projects/13-logmacro/GUIDE.md#expand) · [卫生与路径](projects/13-logmacro/GUIDE.md#hygiene) |
| [14 · derive-builder](projects/14-derive-builder/) | 派生 Builder | [导读](projects/14-derive-builder/GUIDE.md) · [源码](projects/14-derive-builder/src/) | [调用](projects/14-derive-builder/GUIDE.md#call) · [TokenStream](projects/14-derive-builder/GUIDE.md#tokens) · [泛型](projects/14-derive-builder/GUIDE.md#generics) · [展开](projects/14-derive-builder/GUIDE.md#expanded) |
| [15 · mini-vec](projects/15-mini-vec/) | 手写动态数组 | [导读](projects/15-mini-vec/GUIDE.md) · [源码](projects/15-mini-vec/src/) | [初始化](projects/15-mini-vec/GUIDE.md#invariant) · [内存布局](projects/15-mini-vec/GUIDE.md#allocation) · [裸指针](projects/15-mini-vec/GUIDE.md#unsafe) · [析构](projects/15-mini-vec/GUIDE.md#drop) |
| [16 · object-pool](projects/16-object-pool/) | 对象池与守卫 | [导读](projects/16-object-pool/GUIDE.md) · [源码](projects/16-object-pool/src/) | [对象池](projects/16-object-pool/GUIDE.md#checkout) · [生命周期](projects/16-object-pool/GUIDE.md#lifetime) · [Deref](projects/16-object-pool/GUIDE.md#deref) · [Drop](projects/16-object-pool/GUIDE.md#drop) |
| [17 · bounded-queue](projects/17-bounded-queue/) | 并发有界队列 | [导读](projects/17-bounded-queue/GUIDE.md) · [源码](projects/17-bounded-queue/src/) | [条件变量](projects/17-bounded-queue/GUIDE.md#wait) · [排空与关闭](projects/17-bounded-queue/GUIDE.md#close) · [Send 与 Sync](projects/17-bounded-queue/GUIDE.md#send) · [内存序](projects/17-bounded-queue/GUIDE.md#ordering) |
| [18 · rust-ffi](projects/18-rust-ffi/) | 双向 FFI 文本统计 | [导读](projects/18-rust-ffi/GUIDE.md) · [源码](projects/18-rust-ffi/src/) | [ABI 与布局](projects/18-rust-ffi/GUIDE.md#abi) · [指针与切片](projects/18-rust-ffi/GUIDE.md#safety) · [双向链接](projects/18-rust-ffi/GUIDE.md#build) |

## 第三阶段　从执行器读到异步服务

| 程序与运行示例 | 做什么 | 沿源码读 | 重点概念 |
|---|---|---|---|
| [19 · mini-executor](projects/19-mini-executor/) | 单线程执行器 | [导读](projects/19-mini-executor/GUIDE.md) · [源码](projects/19-mini-executor/src/) | [Future](projects/19-mini-executor/GUIDE.md#yield-once) · [Pin](projects/19-mini-executor/GUIDE.md#pin) · [Waker](projects/19-mini-executor/GUIDE.md#wake) · [调度](projects/19-mini-executor/GUIDE.md#local) |
| [20 · mini-reactor](projects/20-mini-reactor/) | 基于 mio 的回显服务 | [导读](projects/20-mini-reactor/GUIDE.md) · [源码](projects/20-mini-reactor/src/) | [mio](projects/20-mini-reactor/GUIDE.md#reactor) · [部分读写](projects/20-mini-reactor/GUIDE.md#partial) · [唤醒](projects/20-mini-reactor/GUIDE.md#waker) · [公平性](projects/20-mini-reactor/GUIDE.md#budget) |
| [21 · mini-runtime](projects/21-mini-runtime/) | 多线程异步运行时 | [导读](projects/21-mini-runtime/GUIDE.md) · [源码](projects/21-mini-runtime/src/) | [任务](projects/21-mini-runtime/GUIDE.md#future) · [轮询](projects/21-mini-runtime/GUIDE.md#poll) · [唤醒](projects/21-mini-runtime/GUIDE.md#wake) · [工作窃取](projects/21-mini-runtime/GUIDE.md#steal) · [回收](projects/21-mini-runtime/GUIDE.md#shutdown) |
| [22 · mini-service](projects/22-mini-service/) | 异步服务抽象 | [导读](projects/22-mini-service/GUIDE.md) · [源码](projects/22-mini-service/src/) | [异步 trait](projects/22-mini-service/GUIDE.md#service) · [组合](projects/22-mini-service/GUIDE.md#layers) · [GAT](projects/22-mini-service/GUIDE.md#gat) · [动态分发](projects/22-mini-service/GUIDE.md#dyn) · [任务边界](projects/22-mini-service/GUIDE.md#tasks) |
| [23 · mini-tracing](projects/23-mini-tracing/) | 异步请求追踪 | [导读](projects/23-mini-tracing/GUIDE.md) · [源码](projects/23-mini-tracing/src/) | [作用域](projects/23-mini-tracing/GUIDE.md#span) · [Future 包装](projects/23-mini-tracing/GUIDE.md#instrument) · [上下文传播](projects/23-mini-tracing/GUIDE.md#propagation) · [属性宏](projects/23-mini-tracing/GUIDE.md#attribute) · [函数式过程宏](projects/23-mini-tracing/GUIDE.md#function-macro) |

## 从一个问题开始

这里列出十个适合快速对照的例子。更多路线见[完整知识索引](READING.md)，也可以直接看[生命周期](READING.md#r-lifetime)、[线程与关闭](READING.md#r-threads)、[并发限制](READING.md#r-limits)和[测试与边界](READING.md#r-tests)。

- **既然都用迭代器，哪里发生了惰性求值？** 对照 [02 的三种搜索](projects/02-minigrep/GUIDE.md#lazy) 和 [05 的错误传播](projects/05-slowlog/GUIDE.md#collect)。先找到谁在取下一项，再看异常时谁会停下来。
- **为什么同样返回一行，有时只需 `&str`，有时需要 `String`？** [02 借用原文](projects/02-minigrep/GUIDE.md#borrow)，[04 复用旧行缓冲区](projects/04-tail/GUIDE.md#buffer)，[06 把匹配行送回主线程](projects/06-pargrep/GUIDE.md#tasks)。区别在于结果被使用时，谁还持有那段字节。
- **`impl` 后面跟的是哪一种类型？** 从 [03 的 trait 实现](projects/03-spanfmt/GUIDE.md#parse) 读到 [04 的参数与返回类型](projects/04-tail/GUIDE.md#generic)，再看 [08 的 HTTP 响应](projects/08-kvserve/GUIDE.md#response) 如何统一多个分支。
- **闭包里看不见的参数从哪里来？** [02 中的 query](projects/02-minigrep/GUIDE.md#filter) 和 [05 中的 self](projects/05-slowlog/GUIDE.md#capture-self) 都来自外层。继续看 [06 的 move 闭包](projects/06-pargrep/GUIDE.md#capture) 和 [07 的 async move](projects/07-httpcheck/GUIDE.md#tasks)，比较谁持有环境，谁驱动执行。
- **调用方不再等待，工作还会继续吗？** [07 收回未完成的请求](projects/07-httpcheck/GUIDE.md#cancel) 与 [08 的写入确认](projects/08-kvserve/GUIDE.md#cancel) 展示了两种不同的取消语义。
- **`T`、`Self::Item`、`for<'a>` 和 `Reply<'a>` 分别由谁决定？** [09 的缓存](projects/09-lru-cache/GUIDE.md#bounds) 由调用者选键和值，[11 的迭代器](projects/11-iterkit/GUIDE.md#item) 由实现选定产出类型。[12 的回调](projects/12-middleware/GUIDE.md#hrtb) 要接受任意一次调用的借用，[22 的 GAT 对照](projects/22-mini-service/GUIDE.md#gat) 则允许返回类型随这次借用改变。
- **为什么有时用 `impl Trait`，有时用 `dyn Trait`？** 先看 [12 如何用两种方式调用同一段逻辑](projects/12-middleware/GUIDE.md#dispatch)，再看 [22 把两条异步报价路径放进一个列表](projects/22-mini-service/GUIDE.md#dyn)。注意服务和它返回的 Future 各自在哪里选择实现。
- **一个值移走后，原来的位置由谁管理？** [15 弹出数组元素](projects/15-mini-vec/GUIDE.md#unsafe) 时缩短有效范围，[16 归还对象](projects/16-object-pool/GUIDE.md#drop) 时用 `None` 填回空位，再对照 [18 跨语言借用缓冲区](projects/18-rust-ffi/GUIDE.md#safety) 时哪些事情需要调用者保证。
- **任务等不到数据时，线程在做什么？** 对照 [17 用条件变量等待的线程](projects/17-bounded-queue/GUIDE.md#wait)、[19 返回 Pending 的任务](projects/19-mini-executor/GUIDE.md#wake)、[20 等待 TCP 事件的循环](projects/20-mini-reactor/GUIDE.md#reactor) 和 [21 从其他队列取任务的工作线程](projects/21-mini-runtime/GUIDE.md#steal)。
- **同一条线程交替执行多个请求，上下文会串吗？** [23 的轮询包装](projects/23-mini-tracing/GUIDE.md#instrument) 解释进入与恢复的时机，[交错测试](projects/23-mini-tracing/tests/context.rs) 让两个任务共享一条线程，再看[同一个任务换到另一条线程](projects/23-mini-tracing/GUIDE.md#migration)后会读到什么。

## 看到宏时，去哪里找它生成的代码？

第一次见到 `#[derive(…)]` 可以先读 [05 的解析过程](projects/05-slowlog/GUIDE.md#derive)。下表四种写法都能直接对照仓库里的宏实现。

| 调用处的写法 | 宏在哪里定义 | 编译时生成什么 |
|---|---|---|
| `event!(…)` | [13 声明宏](projects/13-logmacro/src/lib.rs) | [把重复字段展开为一次普通函数调用](projects/13-logmacro/GUIDE.md#expand) |
| `#[derive(Builder)]` | [14 派生过程宏](projects/14-derive-builder/builder-macro/src/lib.rs) | [为带生命周期和泛型的任务生成构造器及方法](projects/14-derive-builder/src/expanded.rs) |
| `#[instrument]` | [23 属性过程宏](projects/23-mini-tracing/macros/src/lib.rs) | [改写异步函数体，给 Future 绑定上下文](projects/23-mini-tracing/GUIDE.md#attribute) |
| `span_name!(" HTTP ")` | [23 函数式过程宏](projects/23-mini-tracing/macros/src/lib.rs) | [校验名称并生成字符串字面量 `"http"`](projects/23-mini-tracing/GUIDE.md#function-macro) |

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

## 本地运行与连续阅读

本仓库使用 Rust 2024 edition。建议使用新版稳定工具链。完整工作区至少需要 Rust 1.89，第 08 篇使用了 `File::try_lock`。第 18 篇还需要 C 编译器和归档工具。单独阅读或运行其他包无需编译这份 C 示例。以下命令从仓库根目录执行。

```sh
cargo run --quiet -p textstat < projects/01-textstat/fixtures/mixed.txt
cargo run --quiet -p minigrep -- ERROR projects/02-minigrep/fixtures/requests.txt lazy
cargo test --workspace --locked
```

每个项目在 `projects/` 下有独立的 `Cargo.toml` 和入口。`-p` 选择一个包，`--` 后面的参数交给该程序。01–04 和 06 只用标准库。05 用 clap、serde 和 serde_json，07 引入 Tokio 与 reqwest，08 用 Axum 处理 HTTP 请求。

19 和 21 用标准库手写执行器，20 用 mio 接收就绪事件，22 和 23 回到 Tokio。14 和 23 各带一个独立的过程宏包，所以工作区一共包含 25 个包。

首次编译使用第三方库的包时，Cargo 会按 `Cargo.lock` 下载依赖。网络样例和测试均使用本机回环地址，无须外部服务。

安装 [mdBook](https://rust-lang.github.io/mdBook/guide/installation.html) 后运行 `mdbook build`，打开 `target/book/index.html` 即可连续阅读。书稿从各项目引入真实源码和导读。`mdbook test` 检查能独立编译的示例，依赖同包模块或外部 crate 的源码由 Cargo 在工作区内编译测试。

编写和维护要求见 [AGENTS.md](AGENTS.md)。
