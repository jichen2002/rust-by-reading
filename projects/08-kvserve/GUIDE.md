## 追踪一次写入，直到服务重启

**相关路线**　[静态与动态分发][r-dispatch] · [线程与关闭][r-threads] · [取消与回执][r-cancel] · [测试与边界][r-tests] · [符号与库速查][lookup]

客户端发送 `PUT /kv/poem`，请求体为 `青山有月\n江水有声\n`。收到 `204` 后立刻停止服务，再用原日志重启。此时 `GET /kv/poem` 仍能读回这两行。哪个函数有资格决定这个 `204` 何时发出？

先在 [项目源码](https://github.com/jichen2002/rust-by-reading/tree/master/projects/08-kvserve/src) 中找到以下位置。一次只读一行列出的调用路径。路径一和二先回答存储能承诺什么，路径三和四再接上网络与服务的生命周期。

| 路径 | 从哪里开始 | 在哪里停下 | 随手核对 |
|---|---|---|---|
| 1 · 内存 | `store.rs` 的 `Store::execute` | `Change::apply` 或 `Reply::Value` | 字符串现在归谁所有 |
| 2 · 文件 | `journal.rs` 的 `commit` | 下次启动的 `replay` | 哪些失败会阻止确认 |
| 3 · HTTP | `main.rs` 的 `main`，再到 `web.rs` 的 `put` | `dispatch` 生成响应 | 两次 `.await` 分别等什么 |
| 4 · 退出 | `lib.rs` 的 `Server::serve` | `Store::run` 返回，线程被回收 | 谁必须先释放发送端 |

<a id="memory"></a>

### 路径一　从内存表里取出一个值

`type Entries = HashMap<String, String>` 给标准库类型起了一个别名。表拥有每个键和值，任何请求结束后它们仍然有效。`Store<L>` 把这张表和日志实现 `L` 放在一起。`impl<L: CommitLog> Store<L>` 中第一次出现的 `L` 是声明，冒号要求它实现本项目的 `CommitLog`，后面的 `Store<L>` 才是使用。线上用 `Store<Journal>`，测试用 `Store<Broken>` 模拟同步失败。编译器可以在编译时选定对应的 `commit` 实现。

先绕过文件，假设表里已有 `poem`。对 `self.entries.get(&key)` 使用 IDE 的类型提示，会看到 `Option<&String>`。同一线程里的普通查询函数可以把这个引用继续借给调用者。下例把 `&String` 转成 `&str`，以便调用者只依赖文本切片。

```rust
use std::collections::HashMap;

fn lookup<'a>(table: &'a HashMap<String, String>, key: &str) -> Option<&'a str> {
    table.get(key).map(String::as_str)
}

let mut table = HashMap::from([(String::from("poem"), String::from("青山有月"))]);
let borrowed = lookup(&table, "poem").unwrap();
let owned = borrowed.to_owned();
assert_eq!(borrowed, "青山有月");
table.remove("poem");
assert_eq!(owned, "青山有月");
```

这里的 `'a` 只把返回值和表的借用关联起来。用于查找的 `key` 有自己省略的生命周期，与返回值无关。`Option::map` 在 `Some` 时调用 `String::as_str` 一次，遇到 `None` 直接返回 `None`。`borrowed` 最后一次使用后，编译器允许后面的 `remove` 独占借用表。如果把 `assert_eq!(borrowed, …)` 移到 `remove` 之后，删除时仍有活跃的共享借用，代码就无法编译。

在服务里，存储线程刚回信就可以执行下一条删除命令。HTTP 任务却可能还没开始读回复。为允许两边独立前进，`Reply::Value(value.clone())` 创建一个拥有文本的 `String`。复制成本随值的字节数增长。若改用 `Arc<str>` 保存和返回不可变文本，可以用引用计数共享同一份内容，代价是每次克隆、释放都要更新共享计数。

**接着读**　[09 · 用 `&str` 查 `String` 键需要什么保证][p09-borrow]

<a id="match-guard"></a>

#### 什么时候需要匹配守卫

`Command` 表示请求。`Get(String)` 携带一个键，`Write(Change)` 携带一次变更。`Change` 再分为带命名字段的 `Put { key, value }` 和 `Delete { key }`。只有后两种变更会出现在日志里。这样就能从类型上排除“重放一个 GET”的情况。

看 `Store::execute` 中的这条分支，省略了外层 `match`。

```text
Command::Write(Change::Delete { key }) if !self.entries.contains_key(&key) => {
    Ok(Reply::Missing)
}
```

1. 外层模式先识别 `Write`，内层模式识别 `Delete`。`{ key }` 是 `{ key: key }` 的简写，把同名字段交给局部绑定。
2. `if` 是[匹配守卫](https://doc.rust-lang.org/reference/expressions/match-expr.html#match-guards)。条件判断期间只借用待匹配的字段，`contains_key` 查表也只需借用。键不存在时返回 `Missing`，无需占用一个日志序号。
3. 键存在时守卫为假。编译器没有提前移走字段，于是下一条 `Command::Write(change)` 仍能取得完整的 `Change`。这条分支还接收所有 `Put`。带守卫的分支只处理条件满足的情况，检查穷尽性时仍需覆盖条件失败的输入。

接下来依次读 `self.journal.commit(&change)?` 和 `change.apply(&mut self.entries)?`。日志暂借变更，写完归还。`apply(self, …)` 随后消耗变更，新建键时 `Put` 把两个 `String` 移进表。覆盖时 [HashMap::insert](https://doc.rust-lang.org/std/collections/struct.HashMap.html#method.insert) 保留表中原来的键，丢弃本次传入的等价键并换上新值。它返回的旧值在这里被丢弃。移动 `String` 转交了原有字节的所有权，不必再次复制正文。`Reply::Done` 只在这两步都成功时构造。

**回看**　[02 · 命令怎样调用库、统一分支返回值][p02-cli]

<a id="journal"></a>

### 路径二　为什么写完一行还要等待

在 `journal.rs` 里，`Journal` 拥有一个 `File` 和下一条记录的序号。第一次写入会得到下面这行。序号、校验值、JSON 之间各用一个制表符分隔，结尾还有一个 LF。

```text
1	de84d94e	{"op":"put","key":"poem","value":"青山有月\n江水有声\n"}
```

| 调用位置 | 输入和产物 | 值得保留的区别 |
|---|---|---|
| `serde_json::to_string(change)?` | `&Change` 变成紧凑 JSON 字符串 | 换行、制表符等会被转义，值中有多行也只写一条记录 |
| `crc32fast::hash(json.as_bytes())` | 借用 JSON 字节，得到 `u32` | `{crc:08x}` 用至少八位小写十六进制表示，不足补零 |
| `format!` | 把序号、校验值、JSON 和换行拼成新 `String` | 这一步分配了整行，便于一次交给文件接口 |
| `Write::write_all` | 借用整行的字节切片 | 可能调用多次底层写操作，遇到错误时前缀可能已经写出 |
| `File::sync_all` | 要求操作系统同步文件内容和元数据 | 只有返回成功，`commit` 才递增序号并返回 `Ok(())` |

`#[derive(Serialize, Deserialize)]` 是 serde 提供的派生宏，为 `Change` 生成序列化和反序列化实现。`#[serde(tag = "op", rename_all = "lowercase", deny_unknown_fields)]` 指定 JSON 表示法。`op` 选择变体，`Put` 的标签是 `put`，不认识的字段会报错。serde 决定如何把类型交给格式实现，`serde_json` 负责具体的 JSON 读写。只给 `Change` 派生这两个 trait，就能让通道句柄和回复细节留在日志格式之外。

**回看**　[04 · 让刷新失败，观察错误能否传出][p04-io-test]

<a id="replay"></a>

#### 在下一次启动时倒着读这条路径

`Server::open(path: impl AsRef<Path>)` 允许调用者提供能借作 `&Path` 的类型。这里既能接收命令行参数 `&OsString`，也能接收测试里的 `&PathBuf`。`Journal::open` 以可读、追加、必要时创建的方式打开文件，调用 `try_lock` 取得独占锁，再用 `Seek::rewind` 回到文件开头。读写共用文件，追加模式保证写入定位到末尾。锁由文件句柄持有，到它被释放为止。其他程序是否遵循文件锁受平台影响。

`BufReader::new(&file)` 只借用文件。`replay` 接收 `impl BufRead`，所以测试可以直接送入 `&[u8]`。可对照 [04 · 调用者如何选择读取器][p04-generic]。重放循环里有两个常见的所有权问题。

<a id="read-limit"></a>

**为什么 `(&mut reader).take(…)` 要写出借用？** `Read::take` 按值取得接收者，返回一个限制读取字节数的适配器。每轮显式传入短暂的 `&mut reader`，本轮结束时适配器被丢弃，下一轮还可以继续读原来的数据源。这里用的是 `Read::take`，同名的 `Iterator::take` 限制的是元素数量。下面的小例子完整演示一轮只读一部分。

```rust
use std::io::{BufRead, Read};

let mut reader = &b"abc\ndef\n"[..];
let mut line = Vec::new();
let n = (&mut reader).take(4).read_until(b'\n', &mut line).unwrap();
assert_eq!(n, 4);
assert_eq!(line, b"abc\n");
assert_eq!(reader, b"def\n");
```

**为什么多读一个字节？** 最坏情况下，一个控制字节会写成六个 JSON 字节，如 `\u0000`。`MAX_LINE` 根据键和值的上限给转义和固定字段预留空间。每轮最多读取 `MAX_LINE + 1`，多出来的一个字节足以判定超长，避免坏文件一直没有换行时无限扩充 `Vec<u8>`。`line.clear()` 复用此前分配的缓冲区。

`decode` 先确认 UTF-8、结尾 LF、连续序号和校验值。`let Some((seq, rest)) = … else { return Err(…); };` 把成功时的两个切片绑定到后续作用域。失败分支必须离开当前执行路径，否则绑定没有值。`serde_json::from_str` 根据返回类型推断出 `Change`，得到拥有自身数据的字符串，下一轮便可以清空 `line`。

| 表达式 | 得到的类型 | 失败时发生什么 |
|---|---|---|
| `decode(&line, next)` | `io::Result<Change>` | 保留具体原因 |
| `.and_then(\|change\| change.apply(&mut entries))` | `io::Result<()>` | 解码失败就跳过闭包。键值非法或删除缺少前置记录也会失败 |
| `applied.map_err(…)?` | 成功后取出 `()` | 错误补上行号，从 `replay` 提前返回 |

只有行与行之间读到零字节才算正常结束。即使最后一条 JSON 恰好完整，只要缺少 LF，服务也拒绝启动。因为直到 `replay` 成功，`main` 都没有绑定监听端口，部分重放的表不会对外可见。

**对照阅读**　[05 · 首错即停、保留错误或跳过坏行][p05-collect] · [13 · 用 `&mut *out` 临时借出写入器][p13-reborrow]

<a id="http"></a>

### 路径三　把一条 HTTP 请求交给存储线程

`#[tokio::main(flavor = "current_thread")]` 生成启动 Tokio 运行时的同步入口，由当前线程驱动异步任务。启动阶段同步打开日志，此时没有网络请求。随后 `TcpListener::bind(…).await?` 绑定本机端口，`server.serve(listener, tokio::signal::ctrl_c()).await` 才开始长期服务。调用 `tokio::signal::ctrl_c()` 构造一个等待 Ctrl+C 的 Future，传递它的动作本身不会阻塞启动。

在 [命令行入口](https://github.com/jichen2002/rust-by-reading/blob/master/projects/08-kvserve/src/main.rs)，`match args.next()` 先把未传端口和端口非法分开。`None` 才使用默认值 3000。若有参数，`OsString::to_str` 尝试借出 `&str`，`ok_or_else(usage)?` 在不能解码时才调用无参闭包构造错误。接着 `parse::<u16>()` 检查数字和范围，`map_err(|_| usage())?` 把具体解析错误替换成同一条用法提示。传入 `0` 则成功解析为 `u16`，由操作系统在绑定时分配端口。

**回看**　[07 · 在 `send().await?` 后检查状态码][p07-request]

<a id="extract"></a>

#### 拆开处理函数的参数

在 `web.rs` 中，`get(read).put(put).delete(delete)` 把 HTTP 方法和处理函数关联到同一条路由。`.with_state(App { sender })` 向路由提供状态。`App` 通过 `#[derive(Clone)]` 获得克隆实现，克隆里面的发送端只会多一个指向同一队列的句柄。

| 参数 | 冒号右侧的类型 | 左侧模式绑定的值 |
|---|---|---|
| `State(app): State<App>` | Axum 的状态提取器 `State<App>` | 用元组结构体模式拆出 `app: App` |
| `Path(key): Path<String>` | Axum 解码的路径参数 `Path<String>` | 拆出 `key: String` |
| `value: String` | 请求体提取为 UTF-8 字符串 | 直接绑定整个字符串 |

将第一个形参改写为 `state: State<App>`，在函数体第一行再写 `let State(app) = state;`，就能看到类型和模式各自的职责。这里借助了普通 Rust 参数解构。真正从请求中取得数据的能力来自 Axum 的提取器实现。`String` 需要消费请求体，必须放在最后。提取失败时 Axum 已经产生错误响应，`put` 根本不会执行。

`dispatch(app, key, |key| Command::Write(Change::Put { key, value }))` 中，闭包的形参 `key` 由 `dispatch` 在校验后传入，`value` 来自外层请求体。构造变更时必须移走 `value`，所以即使没写 `move`，编译器也会按值捕获它。`impl FnOnce(String) -> Command` 接受一个最多需要被调用一次的构造器。键不合法时一次也不会调用。GET 走相同入口，直接传 `Command::Get`，带一个字段的元组变体本身就可以当构造函数。

**回看**　[01 · 把返回的元组拆成三个值][p01-tuple]

<a id="reply"></a>

#### 两次等待对应两种承诺

| 位置 | 通道与类型 | 完成时能推出什么 |
|---|---|---|
| `app.sender.send(message).await` | 有界 `mpsc::Sender<Message>`，结果为 `Result<(), SendError<Message>>` | 成功表示消息已交给队列。失败说明接收端已关闭，消息未被接受 |
| `response.await` | 当前消息自己的 `oneshot::Receiver<Reply>`，结果为 `Result<Reply, RecvError>` | 成功说明收到执行结果。发送端提前消失时只能确定没有收到回执 |

`mpsc` 表示多个生产者、单个消费者。每个 HTTP 任务都能发送，只有存储线程能按出队顺序修改表。64 个槽位用尽时，`send` 的 Future 挂起等待空位，运行时可以推进其他任务。等待入队的 HTTP 任务仍持有消息，因此单靠这个容量无法限制整个服务占用的内存。

`Message { command, reply }` 把一次性回信地址随命令一起移动。存储线程用 `blocking_recv` 等待消息，可以在专用 OS 线程上阻塞而不占用 Tokio 的网络执行线程。`reply.send(result)` 只发送一次，消耗发送端，无需 `.await`。类似 Go 中把回复 channel 随请求传递的写法，这里 Rust 通过消耗 `Sender` 把“只能回复一次”落实到类型和所有权上。

再把 `while let Some(Message { command, reply }) = rx.blocking_recv()` 拆成三个时刻。

1. 队列暂时为空且还有发送端时，线程等在 `blocking_recv`，没有得到可供模式匹配的值。
2. 收到 `Some(message)` 时，同时拆出命令和回信地址。循环体正常跑完后，回到条件处取下一条。
3. 所有发送端都被丢弃且队列排空后，收到 `None`。模式不匹配，跳过循环体，执行循环后的 `Ok(())`。若循环体内 `self.execute(command)?` 出错，则从函数提前返回 `Err`，不会走到这个正常出口。

**回看**　[06 · 测试用不同通道报告启动和放行][p06-gate]

<a id="response"></a>

#### 为什么各分支都要转成 Response

`put` 的 `-> impl IntoResponse` 隐藏一个具体返回类型。每个处理函数自己的具体类型要统一，和返回 `impl Iterator` 的函数一样。`dispatch` 让 `String`、`StatusCode`、`(StatusCode, &str)` 分别调用 Axum 的 `IntoResponse::into_response`，统一成 `Response`。这也解释了文件顶部为什么要把这个 trait 引入作用域。

`Reply::Value(String::new())` 对应 200 和空响应体，`Reply::Missing` 对应 404。仅比较正文无法区分“空字符串”和“不存在”。

**回看**　[04 · 参数和返回位置的 `impl Trait`][p04-generic] · [07 · 在 `send().await?` 后检查状态码][p07-request]

**接着读**　[12 · 同一个服务怎样改用虚表调用][p12-dispatch]

<a id="cancel"></a><a id="p08-cancel"></a>

#### 已经入队，放弃等待后会怎样？

假设 PUT A 和 PUT B 已经依次入队，B 对应的 HTTP 任务在等待回信时被取消。丢弃的是 B 的 `oneshot::Receiver`。队列已经拥有命令，取消等待本身不会把它取回来。对照 [07 取消等待与取消任务][p07-cancel]，这里还要看存储线程能否继续取消息。

| 只改变 A 的提交结果 | 存储线程接下来做什么 | B 的等待方知道什么 |
|---|---|---|
| A 提交成功 | 继续取 B。若 B 也提交成功，先更新内存，再尝试回信。无人接收时 `let _ = reply.send(result);` 忽略发送失败，不回滚写入 | 没收到回执 |
| A 提交失败 | `self.execute(command)?` 让 `run` 提前返回，接收端随之销毁。仍在队列中的 B 没有执行 | 同样没收到回执 |

[存储单测](https://github.com/jichen2002/rust-by-reading/blob/master/projects/08-kvserve/src/store.rs) 中的 `queued_write_depends_on_previous_commit` 在两种情况下都先丢弃 B 的回信接收端，再运行存储循环。模拟日志记录每次提交尝试的键，分别得到 `["A", "B"]` 和 `["A"]`。测试能看到这份内部记录，客户端仅凭没有回执无法区分两种情况。

**接着读**　[22 · 区分业务超时与任务取消][p22-join-error]

<a id="shutdown"></a><a id="p08-shutdown"></a>

### 路径四　谁让等待中的线程结束

`Server::serve` 取得 `self` 的所有权，调用 `thread::Builder::spawn(move || …)` 把存储、命令接收端以及线程结束通知交给 OS 线程。这个线程拥有 `Store<Journal>`，无需再让每个 HTTP 任务竞争一把保护内存表的互斥锁。

停止参数 `impl Future<Output = io::Result<()>> + Send + 'static` 可以按三项读。`Output = io::Result<()>` 表示停止事件本身也可能出错，`Send` 允许在线程间转移这个 Future，`'static` 排除了对短命局部变量的借用。Future 可以很快完成并被销毁。线上等 Ctrl+C，测试把一个 `oneshot` 接收端移动到 `async move` 里，两者都能满足签名。

`tokio::select!` 等待外部停止信号和线程结束通知。`signal = stop` 分支保留监听结果。`_ = finished` 分支只关心线程结束，返回 `Ok(())`。任一分支完成就通知 Axum 关闭。线程 panic 时，`done` 被释放，`finished` 也会以错误就绪。这里仅用通知触发退出，稍后会通过 `join` 获取真正原因。

| 顺序 | 正常 Ctrl+C | 存储出错 |
|---|---|---|
| 1 | 外部停止信号就绪 | `Store::run` 提前返回，丢弃接收端和未回答的消息 |
| 2 | Axum 停止接收新连接，等待在途请求 | 线程发出结束通知，等待中的请求失去回执，服务开始关闭 |
| 3 | 路由和所有在途任务释放发送端，线程取完已入队命令 | 还没入队的发送失败，已经入队但没有回复的请求按结果未知处理 |
| 4 | `blocking_recv` 得到 `None`，存储线程正常退出 | 服务回收线程并取得内部 IO 错误 |

关键是 `web::router(tx)` 把发送端整个移入路由。假如 `serve` 还保留一个不用的克隆，回收线程时发送者仍然存在，存储循环就可能一直等新消息。把 `join` 移到路由退出之前也有同样的风险。

`worker.join()` 本身会阻塞，代码通过 `spawn_blocking` 交给阻塞任务执行。这里有三层失败，各自来自不同的运行单元。

| 从外向内 | 成功后得到什么 | 失败如何处理 |
|---|---|---|
| Tokio 阻塞任务的 `.await` | 标准线程的 `join` 结果 | `JoinError` 转为 `io::Error` |
| `worker.join()` 的结果 | 存储循环返回的 `io::Result<()>` | OS 线程 panic 转成带说明的错误 |
| `stored?` | `()` | 原样传出存储错误 |

Axum 要求关闭 Future 最终交出 `()`。`notify.send(result)` 在这个 Future 结束前把结果送到另一条一次性通道。先检查存储线程和 HTTP 服务是否正常收尾，最后 `reason.await` 取回信号结果。即使监听失败，服务也会先清理再报告失败。

[在途请求测试](https://github.com/jichen2002/rust-by-reading/blob/master/projects/08-kvserve/tests/http.rs) 先发 PUT 请求头，等到 `100 Continue` 说明服务已准备接收正文，再发送停止信号。补完正文后仍应收到 204，重启也要能读到该值。正常停止没有强制超时，尚在接收请求体的慢连接或未完成的文件操作可能让进程继续等待。

**接着读**　[17 · 输入出错时先关闭队列再返回][p17-close] · [21 · 如何处理尚未完成的任务][p21-shutdown]

<a id="restart-test"></a>

#### 为什么测试里的服务启动三次还用得到同一个文件？

读 [`put_get_restart_delete_restart`](https://github.com/jichen2002/rust-by-reading/blob/master/projects/08-kvserve/tests/http.rs) 时，先找三个所有者。本项目在 `[dev-dependencies]` 中声明 `tempfile`，让测试为每个用例准备一份独立目录。服务本身接收调用者给出的路径。

| 变量 | 类型 | 持有的资源和释放时机 |
|---|---|---|
| `dir` | [`tempfile::TempDir`](https://docs.rs/tempfile/3/tempfile/struct.TempDir.html) | 守卫一直留在测试函数里，离开作用域时尝试递归清理临时目录，析构时忽略清理错误 |
| `path` | `std::path::PathBuf` | `dir.path()` 借出 `&Path`，`join("data.log")` 只拼接出一份拥有路径的值，不创建文件，也不维持目录的寿命 |
| 每轮的 `app` | 测试自定义的 `Running` | `shutdown(self)` 取得控制句柄的所有权，通知该轮服务停止并等待它结束。返回时存储线程已退出，文件锁已释放 |

第一轮写入后核对文件，第二轮重放后删除，第三轮确认键消失。若把前两句合成 `let path = tempdir().unwrap().path().join("data.log");`，类型检查仍会通过，`PathBuf` 却只能留下路径。临时守卫在分号处析构，清理成功时父目录随即消失。这里正好可以和 [02 的借用结束与变量析构][p02-last-use] 对照。

`Running::shutdown` 的三次 `expect` 分别对应 `timeout`、`JoinHandle` 和服务的返回值。测试中的 `timeout(LIMIT, self.task).await` 最外层可能超时，内层任务可能因 panic 或取消而失败，任务正常返回后仍可能携带 `io::Error`。把三层分开，能看出一次失败究竟发生在哪一步。

**回看**　[05 · 模块内测试能直接构造哪些输入][p05-testing]

### 回到最初的 PUT

| 故障或观察点 | 能否确认写入 | 重启后可能看到什么 |
|---|---|---|
| 请求提取失败或队列已关闭 | 没有把这条写命令交给存储 | 此请求没有改变表 |
| 已入队，客户端取消等待 | 未收到回执，无法确认是否执行 | 若前序故障使存储退出，本条没有写入。若已提交且日志完整，重放能恢复这次修改 |
| `write_all` 或 `sync_all` 失败 | 不更新内存，不返回 204，存储停止 | 可能没有新记录、留下半条坏记录，或已经存在完整记录 |
| 同步成功，回复到达前进程中止 | 客户端仍无法确定结果 | 完整日志会被重放 |
| 收到 204 | 已同步文件并更新内存 | 在没有后续修改且日志完好的条件下读回原值 |

`sync_all` 的范围是该文件。这里没有额外同步新文件所在目录，也没有实现多副本恢复。序号能识别中间的缺口，CRC32 能发现许多意外改动，但完整尾部被删掉后，剩余前缀仍可能构成一份有效日志。服务只对可验证的损坏明确报错。

### 核对依据

- Rust 标准库的 [HashMap::get](https://doc.rust-lang.org/std/collections/struct.HashMap.html#method.get)、[Read::take](https://doc.rust-lang.org/std/io/trait.Read.html#method.take)、[Write::write_all](https://doc.rust-lang.org/std/io/trait.Write.html#method.write_all) 和 [File::sync_all](https://doc.rust-lang.org/std/fs/struct.File.html#method.sync_all)。
- [Serde 枚举表示](https://serde.rs/enum-representations.html) 与 [serde_json::from_str](https://docs.rs/serde_json/latest/serde_json/fn.from_str.html)。
- Axum 的 [State](https://docs.rs/axum/latest/axum/extract/struct.State.html)、[参数提取顺序](https://docs.rs/axum/latest/axum/extract/index.html#the-order-of-extractors)、[IntoResponse](https://docs.rs/axum/latest/axum/response/trait.IntoResponse.html) 和 [with_graceful_shutdown](https://docs.rs/axum/latest/axum/serve/struct.Serve.html#method.with_graceful_shutdown)。
- Tokio 的 [mpsc::Sender::send](https://docs.rs/tokio/latest/tokio/sync/mpsc/struct.Sender.html#method.send)、[blocking_recv](https://docs.rs/tokio/latest/tokio/sync/mpsc/struct.Receiver.html#method.blocking_recv)、[oneshot](https://docs.rs/tokio/latest/tokio/sync/oneshot/) 和 [spawn_blocking](https://docs.rs/tokio/latest/tokio/task/fn.spawn_blocking.html)。

[lookup]: ../../READING.md#lookup
[p01-tuple]: ../01-textstat/GUIDE.md#tuple
[p02-cli]: ../02-minigrep/GUIDE.md#cli
[p02-last-use]: ../02-minigrep/GUIDE.md#last-use
[p04-generic]: ../04-tail/GUIDE.md#generic
[p04-io-test]: ../04-tail/GUIDE.md#io-test
[p05-collect]: ../05-slowlog/GUIDE.md#collect
[p05-testing]: ../05-slowlog/GUIDE.md#testing
[p06-gate]: ../06-pargrep/GUIDE.md#gate
[p07-cancel]: ../07-httpcheck/GUIDE.md#cancel
[p07-request]: ../07-httpcheck/GUIDE.md#request
[p09-borrow]: ../09-lru-cache/GUIDE.md#borrow
[p12-dispatch]: ../12-middleware/GUIDE.md#dispatch
[p13-reborrow]: ../13-logmacro/GUIDE.md#reborrow
[p17-close]: ../17-bounded-queue/GUIDE.md#close
[p21-shutdown]: ../21-mini-runtime/GUIDE.md#shutdown
[p22-join-error]: ../22-mini-service/GUIDE.md#join-error
[r-cancel]: ../../READING.md#r-cancel
[r-dispatch]: ../../READING.md#r-dispatch
[r-tests]: ../../READING.md#r-tests
[r-threads]: ../../READING.md#r-threads
