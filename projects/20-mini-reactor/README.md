# 20 · mini-reactor　让 TCP 事件唤醒 Future

单线程、本机 TCP 回显服务。每条连接有独立的非阻塞读写状态，可以同时推进多条连接。使用 [mio](https://docs.rs/mio/latest/mio/) 接收操作系统事件，自己把事件转给等待中的 `Future`，无需 Tokio 或前一个项目。

[中文导读](GUIDE.md) · [入口](src/main.rs) · [事件循环](src/lib.rs) · [单连接状态机](src/echo.rs) · [样本](fixtures/message.txt) · [回环测试](tests/cli.rs)

**跨篇阅读**　[Future 与唤醒](../../READING.md#r-poll) · [同步与异步 IO](../../READING.md#r-network) · [知识速查](../../READING.md#lookup)

## 从一次半关闭开始

在仓库根目录开两个终端。终端 A 启动后会打印 `127.0.0.1:18020`，等一条连接。第二个参数是整批要接受的连接数。

```sh
cargo run --quiet -p mini-reactor -- 18020 1
```

终端 B 在 60 秒内执行以下 Python 3 客户端。它写出[样本](fixtures/message.txt)后只关闭发送方向，接收方向仍可读取完整回显。

```sh
python3 - <<'PY'
import pathlib, socket, sys
data = pathlib.Path("projects/20-mini-reactor/fixtures/message.txt").read_bytes()
with socket.create_connection(("127.0.0.1", 18020), timeout=5) as client:
    client.sendall(data)
    client.shutdown(socket.SHUT_WR)
    with client.makefile("rb") as reply:
        sys.stdout.buffer.write(reply.read())
PY
```

终端 B 输出一行。

```text
echo 青山
```

终端 A 的完整标准输出如下，进程随后正常退出。四个 ASCII 字母、一个空格、两个汉字与 LF 共 12 字节。

```text
127.0.0.1:18020
connections=1 bytes=12
```

如果端口已占用，可以把端口改成 0，让系统分配空闲端口，客户端使用实际打印的端口。

## 行为与边界

- 只绑定 `127.0.0.1`。端口范围 0 到 65535，连接数 1 到 256。`cargo run --quiet -p mini-reactor -- 0 0` 失败，标准输出为空，标准错误含 `用法：mini-reactor PORT COUNT`。
- 原样回显任意字节，无需换行或 UTF-8。TCP 没有消息边界。客户端不关闭发送方向却一直读到 EOF，双方就可能相互等待。大数据传输还需同时读写，避免两边都等发送缓冲区腾空。
- 每个任务保留一个 4096 字节应用缓冲区。客户机陆续连接，直至达到目标数量。全部连接正常读到 EOF 后打印本地成功写出的总字节数。这个数字无法证明对方应用已读取。
- 整批共用 60 秒期限，从 `serve` 开始计时，循环检查时间。超时、连接重置或其他 IO 故障会终止整批，诊断写入标准错误，退出码非零，没有成功汇总。已经回显的部分不会撤回。

## 阅读和验证

从[注册监听器](GUIDE.md#reactor)走到[部分读写](GUIDE.md#partial)，再看[重借用](GUIDE.md#reborrow)、[唤醒](GUIDE.md#waker)和[公平性](GUIDE.md#budget)。`cargo test --locked -p mini-reactor` 会用真实临时端口验证等待中的连接没有挡住下一条、二进制大样本跨多轮仍原样返回，以及参数和超时错误。
