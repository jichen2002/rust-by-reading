# 19 · mini-executor　让三份文档轮流打印

从标准输入读取打印任务，模拟一台打印机每次处理一页。程序只用标准库，自己实现 `Future`、唤醒通知和单线程执行器。它按轮询顺序输出记录，不访问真实打印机。

[导读](GUIDE.md) · [执行器](src/lib.rs) · [打印任务](src/main.rs) · [样本](fixtures/jobs.txt) · [命令行测试](tests/cli.rs)

**跨篇阅读**　[任务与所有权](../../READING.md#r-tasks) · [Future 与唤醒](../../READING.md#r-poll) · [跨任务追踪](../../READING.md#r-trace) · [知识速查](../../READING.md#lookup)

## 看三份任务怎样交错

从仓库根目录运行。

```sh
cargo run --quiet -p mini-executor < projects/19-mini-executor/fixtures/jobs.txt
```

[输入](fixtures/jobs.txt) 是 `draft 3`、`memo 2`、`bill 1`，每行一份文档。标准输出如下。

```text
draft 1/3
memo 1/2
bill 1/1
draft 2/3
memo 2/2
draft 3/3
```

初始顺序来自输入。每完成一页且还有后续页，任务才把自己的编号重新放到队尾。`bill` 一页就结束，第二轮只剩两份。这里的顺序由这套队列与任务共同决定，其他执行器未必采用同一策略。

## 输入及失败

每行两个用空白隔开的字段，名称不能含空白，页数是 1 到 1000 的十进制整数。重复名称是不同任务。空输入正常退出，空行、非法 UTF-8、无效页数或读写失败会以非零状态退出并报告到标准错误。

```sh
printf 'ok 2\nbad 0\n' | cargo run --quiet -p mini-executor
```

解析第 2 行时报错，诊断含 `第 2 行应为名称和页数 1..=1000`。此时还没运行任何任务，标准输出为空。程序把结果先保存在内存，整批完成后写出，写出失败可能留下前缀。内存随任务数和总输出大小增长。

## 从哪个问题开始读

- [第一次 Pending](GUIDE.md#yield-once) 怎样让另一个任务获得机会？
- [固定 Future](GUIDE.md#pin) 后为什么向量仍能扩容？
- [唤醒与调度](GUIDE.md#wake) 怎样合并重复通知、忽略已完成任务的通知？
- [跨任务借用](GUIDE.md#local) 为什么能共用一个 `RefCell`？

`cargo test --locked -p mini-executor` 覆盖实际顺序、错误输入、重复唤醒、过期通知和其他线程唤醒本地任务。执行器不提供抢占、超时、运行中新增任务或 IO 驱动。没有就绪任务时线程会阻塞等待，永远不再安排唤醒的任务会使整个批次无法结束。
