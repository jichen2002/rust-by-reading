# 07 · httpcheck　从一次 HTTP 请求读到多个异步任务

`httpcheck` 按配置检查本机 HTTP 服务。一次运行只检查一轮，每个服务输出一行。看见 `HTTP 503`，说明服务给出了明确答复。看见 `TIMEOUT`，说明检查结束时还没有拿到响应头。**这两种失败会走过 `.await?` 的不同分支。**

[中文导读](GUIDE.md) · [一次请求](src/probe.rs) · [并发与取消](src/lib.rs) · [配置解析](src/config.rs) · [命令行入口](src/main.rs) · [本机样例服务](examples/local_service.rs)

**跨篇阅读**　[任务与所有权](../../READING.md#r-tasks) · [Future 与唤醒](../../READING.md#r-poll) · [同步与异步 IO](../../READING.md#r-network) · [并发限制](../../READING.md#r-limits) · [取消与回执](../../READING.md#r-cancel) · [知识速查](../../READING.md#lookup)

## 用两个终端读一次运行

两个终端都从仓库根目录运行。先在第一个启动样例服务，看到 `样例服务已启动 http://127.0.0.1:18087` 后保持进程运行。端口已被占用时会启动失败，应先确认自己的服务未占用这个端口。

```sh
cargo run -q -p httpcheck --locked --example local_service
```

第二个终端运行检查程序。

```sh
cargo run -q -p httpcheck --locked -- projects/07-httpcheck/fixtures/services.json
```

[services.json](fixtures/services.json) 给出了全部输入。前两个路径立即应答，第三个等 2 秒才发响应头。并发上限为 2，单次请求只等 300 毫秒。

```json
{
  "concurrency": 2,
  "timeout_ms": 300,
  "services": [
    { "name": "ready", "url": "http://127.0.0.1:18087/ok" },
    { "name": "busy",  "url": "http://127.0.0.1:18087/unavailable" },
    { "name": "slow",  "url": "http://127.0.0.1:18087/slow" }
  ]
}
```

一次运行的标准输出如下。列间为制表符，行序始终与配置一致。最后一列是实测耗时，向下取整到毫秒，可能是 `0 ms`。计时器唤醒和任务调度都有开销，`301 ms` 并不意味着超时配置被改写。

```text
ready	OK 200	1 ms
busy	HTTP 503	1 ms
slow	TIMEOUT	301 ms
```

这份输入有两个不健康的服务，退出码为 `1`，标准错误为空。在第一个终端按 Ctrl+C 停止服务，此时再执行检查，若端口不再有监听者，三行都将显示 `NETWORK connect`。

## 输入、输出与退出

命令格式为 `httpcheck <配置文件.json>`。传入一份 UTF-8 JSON 文件，整个文件通过验证后才会开始请求。

- `concurrency` 是可由 `usize` 表示的正整数，限制同时提交且尚未取回结果的检查任务数。`timeout_ms` 是正的 `u32` 毫秒数，独立应用于每个请求。等待空位的时间不计入请求耗时，也没有整批截止时间。
- `services` 至少有一项。名称必须唯一、非空，不含空白或控制字符。未知字段会报错。
- 只检查自己在本机运行的固定服务。URL 解析后的主机须为 `127.0.0.1` 或 `[::1]`，协议为明文 `http`，不接受用户名、密码和片段。程序禁用代理、自动跟随重定向和自动重试。不要在配置中放入密钥或敏感数据。
- 每项只发送一次 GET，以收到响应头为判断依据。程序不读取或验证正文，不能据此判断下载是否完整。样例服务只演示这三个路径，限定本机使用。

| 第二列 | 含义 | 算作健康 |
|---|---|---|
| `OK 200`、`OK 204` 等 | 收到了 2xx | 是 |
| `HTTP 302`、`HTTP 503` 等 | 收到了其他状态码，保留实际数字 | 否 |
| `TIMEOUT` | reqwest 报告超时 | 否 |
| `NETWORK connect` | 未能建立连接，且未归为超时 | 否 |
| `NETWORK transport` | 其他请求错误，例如对端在发送响应头前断开 | 否 |

| 退出码 | 条件 | 对应输出 |
|---|---|---|
| `0` | 全部健康 | 标准输出给出全部记录 |
| `1` | 检查完成，至少一项不健康 | 仍给出全部记录 |
| `2` | 参数、配置、客户端初始化、信号监听、子任务或输出出错 | 诊断写入标准错误。输出设备故障前已写出的行可能可见 |
| `130` | 检查期间接收到 Ctrl+C | 取消本批，标准输出为空，标准错误为 `httpcheck: 已取消本批检查` |

## 读源码的顺序

1. [一次 GET](GUIDE.md#request)　为什么 `send().await?` 遇到 503 仍能执行下一行？
2. [第一次轮询](GUIDE.md#future)　哪些变量要跨过 `.await` 留到下次执行？
3. [复用 Client](GUIDE.md#client)　每个任务都克隆一个句柄，实际共享了什么？
4. [从闭包到异步块](GUIDE.md#tasks)　`move ||`、`async move` 和 `spawn` 分别做什么？
5. [限制并发](GUIDE.md#limit)　第二项先完成，第三项何时获准开始？
6. [中断与退出](GUIDE.md#cancel)　谁持有任务集合，如何确保退出时没有遗留的检查任务？
7. [命令行入口与测试](GUIDE.md#cli)　同包的入口为什么不能直接读配置字段？
8. [本地服务的异步读写](GUIDE.md#local-io)　`take`、`read_line`、`write_all` 分别来自哪个 trait？

在仓库根目录运行 `cargo test -p httpcheck --locked`。[配置测试](tests/config.rs) 检查拒绝条件，[网络测试](tests/checks.rs) 通过本机临时端口验证并发上限、结果顺序、取消和真实进程的退出码。测试不依赖上述样例进程或任何外部服务。依赖已缓存时可在命令末尾加 `--offline`。
