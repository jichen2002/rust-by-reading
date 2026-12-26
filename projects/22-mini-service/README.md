# 22 · mini-service　超时应该从排队前开始算吗？

给本地报价服务加上三层中间件。最外层转换成功响应，中间层限制并发，最内层为每笔报价设置 300 毫秒的处理期限。等待空位的时间不扣减这笔预算。整个程序只在进程内调用，Tokio 计时器模拟上游延迟，不访问网络。

[基础服务与组装](src/catalog.rs) · [异步 trait 与中间件](src/service.rs) · [命令行](src/main.rs) · [中文导读](GUIDE.md) · [集成测试](tests/cli.rs)

**跨篇阅读**　[泛型与关联类型](../../READING.md#r-types) · [静态与动态分发](../../READING.md#r-dispatch) · [守卫与析构](../../READING.md#r-guards) · [并发限制](../../READING.md#r-limits) · [取消与回执](../../READING.md#r-cancel) · [知识速查](../../READING.md#lookup)

## 一批报价

在仓库根目录运行。

```sh
cargo run -q -p mini-service -- projects/22-mini-service/fixtures/requests.txt
```

[输入](fixtures/requests.txt) 的三列依次为商品名、件数和模拟处理毫秒数。苹果每件 300 分，梨每件 450 分，其他名称没有报价。

```text
apple 2 20
orange 1 5
pear 3 60000
pear 1 10
```

[标准输出](fixtures/output.txt) 按输入顺序排列，商品名和状态之间使用制表符。第三行虽然超时，第四行仍能成功。

```text
apple	OK 2 件 600 分
orange	MISSING
pear	TIMEOUT
pear	OK 1 件 450 分
```

## 输入和运行规则

- 只接受一个 UTF-8 文件。每行恰好三个空白分隔的字段。商品名区分大小写，件数为 1 至 65535 的整数，耗时为可解析为 `u32` 的毫秒数。空文件无输出，空行报错。
- 一行一个 Tokio 任务，共用两张许可。最多两笔报价同时进入处理阶段，其余任务仍持有请求等待。程序一次性读取输入并保存所有结果，适合小批量演示。任务数和内存用量会随输入规模增长。
- 先等待指定耗时，再查价。耗时明显超过期限的未知商品也会返回 `TIMEOUT`。计时依赖任务调度，临界时刻的结果不作保证。`MISSING`、`TIMEOUT` 和 `OK` 都表示这一行已有处理结果，整批处理完成返回 0。
- [错误样本](fixtures/bad.txt) 的标准错误为 `mini-service: 第 2 行，数量必须是 1 至 65535 的整数`。参数、文件读取、输入校验或任务错误会让整批失败，标准输出为空，退出码为 1。输出设备故障也返回 1，此前写出的字节可能可见。

## 阅读入口

[解析与类型转换](GUIDE.md#input) · [异步方法与 Send](GUIDE.md#service) · [层层推导泛型](GUIDE.md#layers) · [交换顺序](GUIDE.md#order) · [普通关联类型与 GAT](GUIDE.md#gat) · [两种动态分发](GUIDE.md#dyn) · [任务回收](GUIDE.md#tasks)

`cargo test --locked -p mini-service` 会在暂停的 Tokio 时钟下让两个请求争用一张许可。相同请求、相同预算，只调换两层的顺序，便能观察排队时间对最终结果的影响。
