# 21 · mini-runtime　让一个 Future 在多条工作线程上推进

`mini-runtime` 只用标准库实现一个多线程执行器。每条工作线程有自己的就绪队列，空闲时会从其他队列取工作。命令行把每行数字当成一批采样，分别求和，按原始批次顺序输出。

[执行器与让出操作](src/lib.rs) · [批次求和](src/main.rs) · [调度测试](src/tests.rs) · [命令行测试](tests/cli.rs) · [导读](GUIDE.md)

**跨篇阅读**　[线程与关闭](../../READING.md#r-threads) · [任务与所有权](../../READING.md#r-tasks) · [Future 与唤醒](../../READING.md#r-poll) · [跨任务追踪](../../READING.md#r-trace) · [知识速查](../../READING.md#lookup)

## 三批任务，两条线程

从仓库根目录运行。

```sh
cargo run -q -p mini-runtime < projects/21-mini-runtime/fixtures/batches.txt
```

[batches.txt](fixtures/batches.txt) 每行依次是批次名和至少一个非负整数。

```text
api 24 312 160
db 55 80
web 40
```

标准输出如下，标准错误为空，正常退出。

```text
api 496
db 135
web 40
```

`api` 每加完一个数就通过 `YieldOnce` 让出一次。它分四轮完成，最后一轮从最后一个等待点恢复并返回 496。哪条线程执行每一轮由调度决定，主线程持有三个回应通道，先等 `api`，再等 `db` 和 `web`。

## 失败与关闭

```sh
cargo run -q -p mini-runtime < projects/21-mini-runtime/fixtures/invalid.txt
```

[invalid.txt](fixtures/invalid.txt) 的第 2 行是 `db slow`。标准错误含“第 2 行需要批次名和非负整数”，标准输出为空，程序失败退出。第一个任务可能已经完成，但入口在读完所有批次后才输出。

- 从标准输入读取 UTF-8，用空白分隔字段。数字按 `u64` 解析，用 `u128` 累计。空输入正常退出，无输出。空白行、缺失数字或整数无效都会失败，重复批次名分别处理。
- 读取、结果通道或写入失败都会停止处理，写出阶段失败可能已留下部分记录。
- 库的 `Runtime::new` 接受 1 至 64 条线程。丢弃结果接收端只表示放弃结果。丢弃执行器会取消排队或挂起的工作，等待已经领取任务的线程结束本轮 `poll` 并回收它们。
- 这是协作式调度。执行器无法强行中断长时间不返回的 `poll`。调度队列共用一把锁，任务表和输入批次数都没有硬上限。这里没有网络事件驱动、计时器、优先级或公平性保证。

## 阅读入口

1. [从 async fn 到 Pin](GUIDE.md#future)　怎样把不同任务统一放进任务表？
2. [跟着 496 追四轮 poll](GUIDE.md#poll)　为什么会先唤醒自己再返回 `Pending`？
3. [四种任务状态](GUIDE.md#states)　如何合并重复提醒，避免同一个 Future 被并发轮询？
4. [本地队列和工作窃取](GUIDE.md#steal)　哪些步骤持锁，哪些可以并行？
5. [退出与异常](GUIDE.md#shutdown)　完成、取消和轮询 panic 后，各自还剩下哪些对象？

运行 `cargo test -p mini-runtime --locked`。并发测试使用通道安排任务执行期间和挂起之后的唤醒，还会核对关闭后的遗留唤醒、窃取顺序和任务异常。
