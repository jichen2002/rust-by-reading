# 11 · iterkit　给累计计数器加一层惰性计算

采集器每隔一段时间记录累计发送字节数。`iterkit` 把相邻两次读数换算成这个区间的新增字节数。读数回退时按计数器已重置处理，同时输出 `reset` 标记。

[导读](GUIDE.md) · [两个迭代器](src/lib.rs) · [入口](src/main.rs) · [端到端测试](tests/cli.rs)

**跨篇阅读**　[惰性迭代](../../READING.md#r-iter) · [知识速查](../../READING.md#lookup)

## 五个样本，四个区间

[bytes.txt](fixtures/bytes.txt) 的每一行是一份采样，依次为 `100`、`160`、`160`、`12`、`37`。从仓库根目录运行。

```sh
cargo run -q -p iterkit -- projects/11-iterkit/fixtures/bytes.txt
```

标准输出如下，退出码为 0。

```text
60 ok
0 ok
12 reset
25 ok
```

第一项只提供基准。连续两次 160 表示没有新增字节。160 降为 12 时，这个区间只能确认重置后的 12 字节，下一次就从 12 开始计算。程序无法区分进程重启、整数回绕和数据乱序，也不会猜测重置前漏掉的流量。

## 只取第一个区间

[bad.txt](fixtures/bad.txt) 的四行依次是 `100`、`160`、`invalid`、`210`。

```sh
cargo run -q -p iterkit -- projects/11-iterkit/fixtures/bad.txt 1
```

只输出 `60 ok` 一行并成功退出。两条采样足以算出第一个区间，因而没有请求解析第三行。去掉最后一个参数再运行。

```sh
cargo run -q -p iterkit -- projects/11-iterkit/fixtures/bad.txt
```

这次仍会先写出 `60 ok`，接着在标准错误中报告“第 3 行计数无效”并失败退出。已经写出的行不会撤回。

## 边界和阅读入口

`iterkit <采样文件> [输出区间数]` 接受非负整数上限，默认为 `usize::MAX`。上限为 0 时仍会打开文件，但不请求任何样本。逐行读取 UTF-8，去除两端空白后按 `u64` 解析。零条或一条合法样本没有输出。空行、负数、溢出、文件或写入错误都会让程序失败。

1. [从 Item 读签名](GUIDE.md#item)　区分泛型参数和关联类型，读懂两层枚举。
2. [沿着 next 算一个区间](GUIDE.md#next)　找到首个样本、新基准和错误终点。
3. [检查实际消费量](GUIDE.md#lazy)　看 `take` 怎样改变错误的可见性，以及[测试如何统计上游样本](GUIDE.md#inspect)。

在仓库根目录运行 `cargo test -p iterkit --locked`。测试既检查输出，也统计上游究竟交出了几项。
