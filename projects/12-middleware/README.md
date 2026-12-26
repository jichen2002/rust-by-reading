# 12 · middleware　一次拒绝要不要扣额度？

一个同步请求处理程序，从标准输入逐行读取路径，拒绝不匹配前缀的请求，限制可转交次数，返回路径尾部。借用 Tower 的 `Service` 和 `Layer` 设计，只用标准库。输入是路径文本，不启动 HTTP 服务器。

[精读导读](GUIDE.md) · [服务链](src/lib.rs) · [入口](src/main.rs) · [样本](fixtures/paths.txt) · [CLI 测试](tests/cli.rs)

**跨篇阅读**　[泛型与关联类型](../../READING.md#r-types) · [静态与动态分发](../../READING.md#r-dispatch) · [并发限制](../../READING.md#r-limits) · [知识速查](../../READING.md#lookup)

## 同一份输入跑两次

从仓库根目录运行。每次启动都有两次独立额度。

```sh
cargo run --quiet -p middleware -- static < projects/12-middleware/fixtures/paths.txt
cargo run --quiet -p middleware -- dynamic < projects/12-middleware/fixtures/paths.txt
```

两次标准输出各为四行。

```text
404
200 青山
200 blue
429
```

| 输入 | 剩余额度 | 原因 |
|---|---:|---|
| `/public` | 2 | 未进入额度层 |
| `/api/青山` | 1 | 去掉前缀，借出“青山” |
| `/api/blue` | 0 | 最后一次准入 |
| `/api/red` | 0 | 额度耗尽，不再调用叶子服务 |

`/api/` 后必须至少有一个字符。行末 LF、CRLF 被读取器移除，空行返回 404，不做 URL 解码或路径规范化。404、429 都是逐行处理的正常结果，命令正常退出。模式缺失、多余参数、非 UTF-8 输入和输出错误会导致非零退出并报告到标准错误，已写出的行会保留。

例如 `printf '/api/ok\n\377' | cargo run --quiet -p middleware -- static` 会先输出 `200 ok`，再因非法 UTF-8 失败。程序按行分配字符串，超长单行仍会占用相应内存，额度只在本次运行中有效。

## 阅读顺序

先读 [构造和调用](GUIDE.md#layers)，再比较[关联类型](GUIDE.md#associated)、[高阶生命周期约束](GUIDE.md#hrtb)和[分发方式](GUIDE.md#dispatch)。`cargo test --locked -p middleware` 会额外验证调换包装顺序改变计费结果、回复借用原字符串及两种入口行为一致。
