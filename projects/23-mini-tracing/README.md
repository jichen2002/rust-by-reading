# 23 · mini-tracing　一次请求经过多个任务，路径怎样跟着走？

把标准输入的每一行视为一个请求。每个处理任务再启动一个子任务，统计请求体的 UTF-8 字节数。程序记录每次处理所在的路径，演示如何让异步任务在等待、恢复和切换时保留正确的追踪上下文。

[导读](GUIDE.md) · [样例程序](src/main.rs) · [上下文和 Future](src/lib.rs) · [两种过程宏](macros/src/lib.rs) · [任务交错测试](tests/context.rs) · [命令行测试](tests/cli.rs)

**跨篇阅读**　[守卫与析构](../../READING.md#r-guards) · [宏展开](../../READING.md#r-macros) · [任务与所有权](../../READING.md#r-tasks) · [取消与回执](../../READING.md#r-cancel) · [跨任务追踪](../../READING.md#r-trace) · [知识速查](../../READING.md#lookup)

## 看看子任务继承了谁

在仓库根目录运行。输入[样本](fixtures/requests.txt)为两行 `青山` 和 `blue sky`。

```sh
cargo run --quiet -p mini-tracing < projects/23-mini-tracing/fixtures/requests.txt
```

```text
http-1/handle begin
http-1/handle/measure bytes=6
http-1/handle end
http-2/handle begin
http-2/handle/measure bytes=8
http-2/handle end
```

两个根路径的编号来自输入顺序。`handle` 和 `measure` 是属性宏从函数名提取的跨度名称。子任务先继承 `http-1/handle`，再进入 `measure`。等它返回，父任务记录的仍是 `http-1/handle`。

报告按输入顺序分组，不能靠行序推断并发调度先后。[集成测试](tests/context.rs) 在单线程运行时用屏障强制两项任务重叠，并比较显式绑定与未绑定的子任务。

## 输入、失败与代价

- 读取 UTF-8 到 EOF，保留普通空格，去掉末尾 LF 或 CRLF。空行产生一次零字节请求，空输入没有输出。正常结束时退出码为 0，标准错误为空。
- `printf 'ok\n\377' | cargo run --quiet -p mini-tracing` 遇到非法 UTF-8，在提交任务前失败。标准输出为空，标准错误由 Rust 报告，退出码非零。任务异常、读取或输出失败也会报错，写出失败可能留下部分记录。
- 样例一次读完整批，保留所有任务句柄和输出，适合小输入。每次包装样例中的 Future 会分配一个 `Box`，每次构造子路径会拼接文本。只演示本地上下文传播，没有实现跨进程标识、时间采集、采样、存储和导出。
- `#[instrument]` 处理不带宏参数的安全 `async fn`，示例假定主库在调用方使用 `mini_tracing` 路径。`span_name!` 接收单个字符串字面量，剔除两端空白后只允许非空 ASCII 字母、数字、连字符和下划线。动态构造的路径不经过这个宏。

## 阅读与验证

先看[上下文](GUIDE.md#span)与[每次轮询的恢复逻辑](GUIDE.md#instrument)，接着看[同一个任务换线程](GUIDE.md#migration)和[新建子任务](GUIDE.md#propagation)的区别，分清[停止等待和取消任务](GUIDE.md#join)，最后读[属性宏](GUIDE.md#attribute)和[函数式过程宏](GUIDE.md#function-macro)。

```sh
cargo test --locked -p mini-tracing -p mini-tracing-macros
```

除了 CLI 和任务交错，测试还覆盖 `Pending`、取消、panic 展开、提前返回、手写展开与宏行为一致，以及两个错误输入会在编译时被拒绝。
