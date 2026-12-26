# 17 · bounded-queue　给日志处理加上容量限制

主线程逐行读入延迟样本，另一条线程按服务名汇总最大耗时。两者之间的阻塞队列有固定容量，写得太快时生产者会等待消费者腾出位置。

[队列实现和并发测试](src/lib.rs) · [应用入口](src/main.rs) · [导读](GUIDE.md) · [命令行测试](tests/cli.rs)

**跨篇阅读**　[生命周期](../../READING.md#r-lifetime) · [线程与关闭](../../READING.md#r-threads) · [知识速查](../../READING.md#lookup)

## 用一个槽传五条记录

从仓库根目录运行。唯一的命令行参数是容量。

```sh
cargo run -q -p bounded-queue -- 1 < projects/17-bounded-queue/fixtures/latency.txt
```

[latency.txt](fixtures/latency.txt) 每行是服务名和耗时，单位为毫秒。

```text
api 24
db 80
api 312
db 55
web 40
```

标准输出按服务名排序，正常退出。

```text
api 312
db 80
web 40
```

`api` 的峰值从 24 更新为 312，`db` 的 55 没有超过先前的 80。把容量换成 10，统计结果相同。容量只限制还在排队的样本数量，输入缓冲区、等待入队的值、正在处理的值和汇总表另占内存。

## 输入错误也必须关闭队列

```sh
cargo run -q -p bounded-queue -- 1 < projects/17-bounded-queue/fixtures/invalid.txt
```

[invalid.txt](fixtures/invalid.txt) 第二行是 `db slow`。主线程停止生产，关闭队列，回收消费者。标准错误含“第 2 行样本无效”，标准输出为空，进程失败退出。

- `bounded-queue <正整数容量>` 要求一个非零的 `usize`。缺参数、多参数或容量非法均失败。
- 输入为 UTF-8，每行恰好两个空白分隔的字段，耗时必须能解析为 `u64`。空输入成功且无输出，空行无效。读取失败会停止处理，写入失败可能已经留下部分输出。
- 库支持多生产者和多消费者。队列先进先出，线程获得锁的顺序由调度决定。生产结束后由协调方显式关闭，关闭前已入队的值仍可被取走。
- 队列面向正常线程退出和可报告的输入错误，不提供超时、异常线程自动替换或锁中毒恢复。

## 阅读入口

1. [等待与通知](GUIDE.md#wait)　为什么必须用 `while` 重新检查队列？
2. [关闭协议](GUIDE.md#close)　生产者怎样拿回未入队的值？消费者何时结束？
3. [所有权与线程](GUIDE.md#send)　`T: Send` 为什么足以让多条线程共享这里的队列？
4. [观察等待数量](GUIDE.md#ordering)　为什么这里用 `Relaxed`？它不能用来判断什么？

运行 `cargo test -p bounded-queue --locked`。并发测试等线程实际进入等待区后再执行唤醒，另外核对多生产者与多消费者之间的每条记录只交接一次。
