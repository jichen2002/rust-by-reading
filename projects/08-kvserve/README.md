# 08 · kvserve　一次 PUT 何时才能回答成功？

`kvserve` 是一个只监听本机的 UTF-8 键值服务。HTTP 请求可以并发到达，读写命令由一条存储线程依次执行。每次修改都会追加到文件并等待同步成功，重启时从文件恢复内存表。

[中文导读](GUIDE.md) · [入口](src/main.rs) · [服务与关闭](src/lib.rs) · [HTTP](src/web.rs) · [存储](src/store.rs) · [日志](src/journal.rs) · [端到端测试](tests/http.rs)

**跨篇阅读**　[静态与动态分发](../../READING.md#r-dispatch) · [线程与关闭](../../READING.md#r-threads) · [取消与回执](../../READING.md#r-cancel) · [测试与边界](../../READING.md#r-tests) · [知识速查](../../READING.md#lookup)

## 先写入，重启后再读

在仓库根目录打开两个终端。以下命令使用 Bash 或 zsh、`curl` 和支持 [File::try_lock](https://doc.rust-lang.org/std/fs/struct.File.html#method.try_lock) 的 Rust 1.89 或更新版本。

**终端 A** 创建一个临时目录并启动服务。记住这个终端里的 `$work`，重启时要沿用同一份日志。

```sh
work=$(mktemp -d)
cargo run --quiet -p kvserve -- "$work/data.log" 3000
```

启动成功后标准输出只有一行。省略端口时默认使用 3000，传入 0 可以让系统选择空闲端口。若改了端口，下一步也要使用实际打印的地址。

```text
http://127.0.0.1:3000
```

**终端 B** 写入并读回[两行文本](fixtures/value.txt)。`--data-binary` 会保留文件末尾的换行，`-w` 在响应体之后打印状态码。

```sh
url=http://127.0.0.1:3000/kv/poem
curl -sS -w '%{http_code}\n' -X PUT --data-binary @projects/08-kvserve/fixtures/value.txt "$url"
curl -sS -w '%{http_code}\n' "$url"
```

```text
204
青山有月
江水有声
200
```

**终端 A** 按 Ctrl+C，等程序退出，再读取日志并重启。不要再次运行 `mktemp`。

```sh
cat "$work/data.log"
cargo run --quiet -p kvserve -- "$work/data.log" 3000
```

这就是[真实日志样本](fixtures/journal.txt)。前两处分隔符是制表符，JSON 中的 `\n` 是反斜杠和字母 n，整条记录只占一行。

```text
1	de84d94e	{"op":"put","key":"poem","value":"青山有月\n江水有声\n"}
http://127.0.0.1:3000
```

**终端 B** 先确认重启后仍有值，再删除并查询一次。

```sh
curl -sS -w '%{http_code}\n' "$url"
curl -sS -w '%{http_code}\n' -X DELETE "$url"
curl -sS -w '%{http_code}\n' "$url"
```

```text
青山有月
江水有声
200
204
404
```

回到终端 A 按 Ctrl+C。重启时先应用第 1 行的写入，再应用第 2 行的删除，查询仍会得到 404。

## 接口边界

| 请求 | 行为 | 状态码 |
|---|---|---|
| `PUT /kv/{key}` | 请求体原样作为 UTF-8 值，允许空字符串，同名键覆盖 | 成功 204，无响应体 |
| `GET /kv/{key}` | 返回保存的文本，保留原有换行 | 存在 200，不存在 404 |
| `DELETE /kv/{key}` | 删除已有键，未命中时不追加日志 | 成功 204，不存在 404 |
| 键或值非法 | 已匹配的键经 URL 解码后最多 256 字节，不含 `/`，不等于 `.` 或 `..`。PUT 内容必须是 UTF-8 | 400 |
| PUT 内容过大 | 最大 65,536 字节，按 UTF-8 编码后的长度计算 | 413 |
| 存储不可用 | 入队失败返回“存储已关闭”，入队后失去回复返回“未收到存储确认，结果未知” | 503，前提是连接仍可用 |

空路径 `/kv/` 没有匹配到键，返回 404。键里的中文可以按 URL 规则编码，例如 `/kv/%E8%AF%97` 表示 `诗`。值无需套 JSON 引号。

## 损坏的日志会发生什么

[损坏样本](fixtures/broken.txt) 把“山”换成了“川”，保留原校验值。JSON 仍能解析。终端 A 用刚才的临时目录启动这份副本。

```sh
cp projects/08-kvserve/fixtures/broken.txt "$work/bad.log"
cargo run --quiet -p kvserve -- "$work/bad.log" 3000
```

程序以非零状态退出，标准错误包含 `日志第 1 行无效，CRC32 校验失败`。它在绑定端口之前中止，原文件保留。遇到半条记录、序号不连续、非法字段或删除不存在的键也会停止重放。日志被另一个实例锁定、父目录不存在或端口被占用，启动同样会失败。

## 这份服务承诺到哪里

- **确认顺序**　追加整条记录，等待 `File::sync_all`，更新内存，最后回复。写入或同步失败时停止存储并关闭服务。未收到成功回复的操作可能已经写入，重启前应先保留原文件，核查可恢复的状态。
- **并发与退出**　命令队列有 64 个槽位。满时发送任务等待，其他网络任务仍能运行。队列容量没有限制连接总数。正常处理 Ctrl+C 时停止接收新连接，等待在途请求与队列处理完，再回收线程。存储出错会提前结束循环，[已入队的命令也可能没有执行](GUIDE.md#cancel)。慢客户端或迟迟未完成的磁盘操作可能拖延退出。若 Ctrl+C 监听失败，进程也会完成清理并以失败状态退出。
- **持久化边界**　使用本地普通文件和独占文件锁。CRC32 可帮助发现意外损坏，无法证明文件来源，也无法发现末尾若干完整记录一起丢失。没有同步父目录、自动修复、日志压缩、多键事务或副本机制。
- **适用规模**　启动扫描全部历史，内存表保存现有全部键值。每次成功修改都同步一次文件，读请求也会排在写入之后。仅适合可信环境里的小规模演示，没有鉴权和 TLS。

## 怎样核对代码

从 [内存中的所有权](GUIDE.md#memory)、[日志写入](GUIDE.md#journal)与[重放](GUIDE.md#replay)、[HTTP 处理](GUIDE.md#http)、[关闭流程](GUIDE.md#shutdown) 四条路径入手。运行下面的命令可在独立临时目录里重现边界用例，无须先启动服务。

```sh
cargo test --locked -p kvserve
```

[三次启动如何共用一份日志](GUIDE.md#restart-test) 说明临时目录由谁清理。[集成测试](tests/http.rs) 通过本地 TCP 发送 HTTP 请求，检查并发、重启、损坏日志和独占锁。模块内的单元测试还覆盖写入失败、取消等待、队列关闭和丢失确认。
