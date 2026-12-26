## 沿着一条 503 读到任务退出

**相关路线**　[任务与所有权][r-tasks] · [Future 与唤醒][r-poll] · [同步与异步 IO][r-network] · [并发限制][r-limits] · [取消与回执][r-cancel] · [符号与库速查][lookup]

[样例服务](https://github.com/jichen2002/rust-by-reading/blob/master/projects/07-httpcheck/examples/local_service.rs) 的 `/unavailable` 路径立即发送 `503 Service Unavailable`，`/slow` 则要等两秒。检查程序给每个请求 300 毫秒。先跟踪 `busy` 这一行，看看它为何能带着状态码从子任务一路回到标准输出。

<a id="request"></a>

## 1　`.await?` 先等什么，又检查什么？

打开 [probe.rs](https://github.com/jichen2002/rust-by-reading/blob/master/projects/07-httpcheck/src/probe.rs)，先读 `status`。这个函数借客户端，用掉一个 URL。等待完成后，要么交出一个状态码，要么交出一次请求错误。

```text
async fn status(client: &Client, url: Url) -> reqwest::Result<StatusCode> {
    let response = client.get(url).send().await?;
    Ok(response.status())
}
```

这里的 `async fn` 容易误读。箭头右边写的是**等待完成后得到的类型**。直接调用 `status(client, url)` 得到一个具体类型由编译器生成的值。用它实现的接口来描述，就是 `impl Future<Output = reqwest::Result<StatusCode>>`。`Future` 是标准库的 trait，`Output` 是它的关联类型。`Output = ...` 在约束类型，和给局部变量赋值无关。

`reqwest::Result<T>` 是 `Result<T, reqwest::Error>` 的别名。把函数体里那一行按从左到右的顺序拆开，先观察 `?` 之前的类型。

| 当前表达式 | 得到什么 | 这一步做了什么 |
|---|---|---|
| `client.get(url)` | `reqwest::RequestBuilder` | 借客户端，取走本次 URL，描述一次 GET |
| `builder.send()` | `impl Future<Output = reqwest::Result<reqwest::Response>>` | 消耗构造器，返回一个将来能产出请求结果的值 |
| `sending.await` | `Result<Response, reqwest::Error>` | 在当前任务里驱动请求，等到成功或失败 |
| `result?` | 成功时为 `Response` | 否则从 `status` 提前返回错误 |
| `response.status()` | `StatusCode` | 借响应取出可独立保存的状态码 |

按这些名字写成普通控制流，下面几行可以放回 `status` 函数体，替换原来的两行。

```text
let builder = client.get(url);
let sending = builder.send();
let result = sending.await;
let response = match result {
    Ok(response) => response,
    Err(error) => return Err(error),
};
Ok(response.status())
```

这里的错误类型相同，所以等价写法直接返回 `Err(error)`。传播到别的错误类型时，`?` 还可以借助 `From` 做转换。`.await` 和 `?` 各管一步。如果 Future 的输出就是普通数字，`.await` 后直接得到数字，没有这一层 `Result` 可以用 `?` 解开。

现在追踪两个请求。

| 所在位置 | `busy` | `slow` |
|---|---|---|
| `send().await` | `Ok(response)`，响应已有 503 状态码 | `Err(error)`，`error.is_timeout()` 为真 |
| `status(...).await` | `Ok(StatusCode::SERVICE_UNAVAILABLE)` | `Err(error)`，由 `?` 提前返回 |
| `probe(...).await` | `Report`，里面是 `Outcome::Http(code)` | `Report`，里面是 `Outcome::Timeout` |
| `report.healthy()` | `false` | `false` |

收到响应头就可以读状态码。reqwest 另外提供 `error_for_status` 把 4xx 和 5xx 转成错误，这里保留状态码，方便区分 HTTP 响应和网络故障。`probe` 用 `Err(error) if error.is_timeout()` 先判断超时。守卫不成立时继续匹配后面的 `Err(error)`，把其余错误保留在 `Outcome::Network` 里。

于是 `probe` 可以直接写 `async fn probe(...) -> Report`。一项失败已经是报告内容，下一项仍值得检查。`status` 中的 `?` 只结束了这一层调用。

**接着读**　[08 · 请求如何进入存储线程][p08-http] · [08 · 各分支先转成同一种 `Response`][p08-response]

<a id="future"></a><a id="p07-future"></a>

## 2　调用了异步函数，为什么函数体还没开始？

把网络暂时拿掉。这段代码只用标准库，拿一个计数器观察第一次轮询。`rustdoc` 测试会运行其中的断言。

```rust
use std::cell::Cell;
use std::future::Future;
use std::pin::pin;
use std::task::{Context, Poll, Waker};

async fn observe(count: &Cell<u32>) -> u32 {
    count.set(count.get() + 1);
    count.get()
}

let count = Cell::new(0);
let future = observe(&count);
assert_eq!(count.get(), 0);

let mut future = pin!(future);
let mut context = Context::from_waker(Waker::noop());
assert_eq!(future.as_mut().poll(&mut context), Poll::Ready(1));
assert_eq!(count.get(), 1);
```

`Cell<u32>` 允许通过共享引用读写这个数字。构造 `future` 时，参数已经交给它，但计数仍为零。第一次 `poll` 才进入函数体。这里没有要等的 I/O，一次就返回了 `Poll::Ready(1)`。已经完成的 Future 不应再次轮询。

[`Future::poll`](https://doc.rust-lang.org/std/future/trait.Future.html#tymethod.poll) 的接收者是 `Pin<&mut Self>`。异步计算暂停时，内部可能保存指向自身其他字段的借用。`pin!` 在局部固定这个值，`as_mut()` 从已有的固定引用取得一次较短的可变借用。普通应用写 `.await` 就能让编译器处理这些细节。

真实请求可能走另一条路。

1. 执行器轮询任务。执行到 `sending.await`，当前任务继续轮询内部的请求 Future。
2. 如果响应头还没到，请求会安排好唤醒通知并给出 `Poll::Pending`。这个等待向外传递，执行器可以去驱动别的任务。
3. 网络或计时器有进展时，相关的 `Waker` 通知执行器，这个任务值得再轮询。收到唤醒时仍可能没有完整结果。
4. 当内部得到 `Poll::Ready(result)`，`.await` 表达式才产生 `result`，随后才执行 `?`。

例子里的 `Waker::noop()` 忽略唤醒，只适用于这里已知能立即完成的演示。真实网络请求由 Tokio 提供执行器、网络事件和计时器。`.await` 是**可能**暂停的位置，操作已经就绪时会直接继续。把同步阻塞操作塞进 `async fn`，执行到那里依然会卡住当前线程。

再看 `probe` 中的 `let start = Instant::now()`。调用 `status(client, service.url).await` 时，URL 已经移交给内部计算，恢复后还需要 `start` 计算耗时、`service.name` 组装报告。编译器要让这些仍有用途的状态跨过暂停点。把整个异步函数想成一个随轮询前进的状态机很有帮助，但它的具体内存布局由编译器决定。

**接着读**　[19 · 第一次轮询怎样安排下一次执行][p19-yield-once] · [20 · 套接字上的 `Poll` 和任务的 `Poll`][p20-reactor]

<a id="client"></a>

## 3　每项都克隆 Client，怎样共享连接池？

转到 [lib.rs](https://github.com/jichen2002/rust-by-reading/blob/master/projects/07-httpcheck/src/lib.rs) 的 `run`。先建一个 `Client`，所有检查沿用同一套规则。这里有两条独立的边界。

- [Config::parse](https://github.com/jichen2002/rust-by-reading/blob/master/projects/07-httpcheck/src/config.rs) 把 JSON 先解析成 `FileConfig`，再逐项转换成 `Service`。`NonZeroUsize` 拒绝零并发。`matches!(url.host_str(), Some("127.0.0.1" | "[::1]"))` 匹配 URL 解析器给出的主机字段，竖线连接两个可选模式。最后一项错误也会拒绝整批，前面的服务还没有收到请求。
- `Client::builder()` 配置请求策略。`no_proxy()` 禁用代理，`redirect(Policy::none())` 让 302 留在原地，`retry(never())` 关闭自动重试。`timeout(config.timeout)` 给每次请求设置期限。reqwest 的请求超时可以覆盖正文读取，本例在响应头到达时就取状态码并释放响应。

`drive` 的循环内有个同名绑定 `let client = client.clone();`。右边读取循环外的句柄，左边的名字只在本轮剩余部分可见。子任务把新句柄移走。进入下一轮，外层句柄仍可继续克隆。

[reqwest 的 Client](https://docs.rs/reqwest/0.12/reqwest/struct.Client.html) 内部使用 `Arc` 共享状态，克隆句柄可以复用连接池，无须再给每个任务建一套客户端。共享连接池不保证复用某一条 TCP 连接。样例服务明确返回 `Connection: close`。即便对端支持长连接，丢弃尚未读完的 HTTP/1 响应正文也可能让这条连接无法复用。

**回看**　[06 · 共享查询词，匹配行随报告返回][p06-tasks]

<a id="tasks"></a><a id="p07-tasks"></a>

## 4　`async move` 把什么交给了谁？

`drive` 中的这段代码同时写了构造和提交两个动作。先读括号里面。

```text
jobs.spawn(async move {
    let report = probe::probe(&client, service).await;
    (index, report)
});
```

`async move { ... }` 产生一个 Future。`move` 要求按值捕获用到的外部变量。`client` 是本轮克隆出的句柄，`service` 拥有名字和 URL，这两项会被移入。下标 `index` 是 `usize`，按值捕获会复制这个数字。异步块最后的元组没有分号，于是它的 `Output` 是 `(usize, Report)`。

和 [06 · 交给工作线程的闭包][p06-capture]放在一起读，可以把三个决定分开。

| 表达式 | 构造出什么 | 什么动作才会执行其中的代码 |
|---|---|---|
| `move \|\| query.len()` | 按值捕获的无参闭包 | 调用闭包，例如交给一个工作线程后由它调用 |
| `async move { query.len() }` | 按值捕获的 Future | 执行器直接或间接轮询它 |
| `jobs.spawn(future)` | 提交给 Tokio 的任务，调用返回 `AbortHandle` | 运行时自行调度这个任务，集合负责收取结果 |

`move` 决定捕获方式。第一个闭包只读字符串，仍然可以多次调用。第二个 Future 产出最终值后就完成了。二者都不会仅仅因为写了 `move` 就获得一个线程。

[`JoinSet::spawn`](https://docs.rs/tokio/latest/tokio/task/struct.JoinSet.html#method.spawn) 对这个 Future 要求 `Future<Output = T> + Send + 'static`，对产出的 `T` 也要求 `Send + 'static`。`Send` 表示能安全地在线程之间转移所有权。即便本例选择单线程运行时，调用这个 API 仍要满足它的签名。`'static` 约束禁止任务依赖较短的外部借用，任务自己拥有的普通 `String` 可以在任务结束时释放。

下面的反例隔离了 `'static` 这一项约束。`move` 移入的是指向局部字符串的切片，它仍依赖 `name`。

```compile_fail,E0597
fn require_static<T: 'static>(_: T) {}

let name = String::from("busy");
let borrowed = name.as_str();
require_static(async move { borrowed.len() });
```

那为什么真正的代码可以写 `probe::probe(&client, service).await`？`client` 已经在外层异步块内。内层 `probe` 只在这个任务里借它，外层一直等到内层结束。可以把 `status` 的输入借用写全为 `status<'a>(client: &'a Client, url: Url)`。生成的 Future 可以持有这份借用，等待结束得到的 `StatusCode` 自身不含引用。

如果习惯 Go，`go f()` 更接近这里的提交动作。Rust 可以先把未来的计算存进变量，再决定在哪里驱动。直接在循环里写 `probe(...).await` 会等上一项结束才进下一轮。`jobs.spawn(...)` 先提交多项，稍后的 `jobs.join_next().await` 才负责等待其中一项完成。

**对照任务的边界**　[06 · 区分拥有字符串和持有短借用][p06-static] · [19 · 单线程执行器能借哪些局部数据][p19-local]

**谁负责驱动**　[19 · 在本地执行器中登记任务][p19-submit] · [22 · 服务方法返回的 Future 需要哪些约束][p22-service] · [23 · 子任务为何需要单独绑定上下文][p23-propagation]

<a id="limit"></a>

## 5　上限为二，第三项什么时候开始？

`drive` 同时持有三组数据。`pending` 从配置取出还没提交的服务，`jobs: JoinSet<(usize, Report)>` 跟踪已提交且未取回的任务，类型参数描述每个任务成功返回的值，`ready` 存放已经拿回的 `(usize, Report)`。`config.services.into_iter().enumerate()` 按值遍历向量并配上从零开始的下标。`pending.next()` 每次给出 `Option<(usize, Service)>`。

假设 `busy` 比 `ready` 先结束。下面的第一列记录调度器采取的动作。表中 `ready` 是样例服务名。

| 动作 | 未提交 | 集合中的服务 | 已取回的原始下标 |
|---|---|---|---|
| 首次填满两个位置 | slow | ready、busy | 空 |
| 取回 busy 的 503 | slow | ready | 1 |
| 补入 slow | 空 | ready、slow | 1 |
| 取回 ready 的 200 | 空 | slow | 1、0 |
| 取回 slow 的超时 | 空 | 空 | 1、0、2 |

`while jobs.len() < config.concurrency` **在提交之前**检查容量。集合还包含执行完但尚未取走的任务，因此实际在执行的检查数不会超过这个上限。`join_next` 取回任意一项完成结果后，才会空出一个位置。即便第一个请求很慢，也无须按提交顺序排队等待它。

`jobs.join_next().await` 的具体类型是 `Option<Result<(usize, Report), JoinError>>`。从外到内拆开可见三条控制流。

- `None` 表示集合已空。由于并发上限必定大于零，刚才的填充循环也已经耗尽输入，此时可以退出。
- `Some(Err(error))` 表示任务没有正常产出元组，例如子任务 panic。`result?` 从 `drive` 返回 `JoinError`。
- `Some(Ok((index, report)))` 会把一条记录移进 `ready`，无论该服务是否健康。

`sort_unstable_by_key(|(index, _)| *index)` 排序时借用每个元组，闭包中的 `index` 是 `&usize`，解引用后复制出排序键。每个下标唯一，不需要稳定排序。紧跟着的 `into_iter().map(|(_, report)| report).collect()` 按值消费元组，去掉下标，把记录移到最终向量。`map` 只描述变换，`collect` 才驱动它。

这套方案用最多 `k` 个未回收的检查任务处理 `n` 项配置。配置与结果仍占用与 `n` 成正比的空间，最后还要排序。按完成顺序直接打印可以更早看到首行，但会失去固定顺序和取消时整批不输出的约定。

**回看**　[06 · 报告先到，为什么仍要等][p06-order]

**接着读**　[12 · 中间件顺序怎样决定 404 是否扣额度][p12-layers] · [22 · 每行先建任务，再在任务里等许可][p22-tasks]

<a id="cancel"></a><a id="p07-cancel"></a>

## 6　Ctrl+C 到来时，谁还有权取消任务？

回到 `run` 的第二个参数 `stop: impl Future<Output = io::Result<()>>`。这是参数位置的 `impl Trait`，调用者可以传来不同类型的 Future，只要等待结果是 `Result<(), io::Error>`。命令行传 `tokio::signal::ctrl_c()`，测试可以传一个始终不就绪的 `std::future::pending()`，也可以等测试服务收到指定请求后产生 `Ok(())`。

`tokio::select!` 在同一个任务里等待两个分支。`biased;` 让它在每次轮询时先检查 `stop`。若两者都已经就绪，程序优先处理停止信号。它不能抢占一段正在执行的同步代码。

| 获胜的分支 | 成功时的变换 | 失败时的变换 |
|---|---|---|
| `signal = stop` | `map(\|()\| Batch::Cancelled)` 将空元组变为取消标记 | `map_err(Error::from)` 包装监听错误 |
| `reports = drive(...)` | `map(Batch::Finished)` 把整份向量放进枚举变体 | 同样包装 `JoinError` |

这里的 `map` 作用在 `Result` 上，已有 `Ok` 时马上执行转换。`Batch::Finished` 是可以直接传入的变体构造函数。两行都返回 `Result<Batch, Error>`。`Error` 是项目给 `Box<dyn std::error::Error + Send + Sync>` 起的别名，便于把不同来源的错误交给同一个入口。

关键是 `jobs` 放在 `run` 里，`drive` 只拿到 `&mut jobs`。停止分支先结束时，`select!` 丢弃还没完成的 `drive`，未提交的服务与已收集的部分报告随之释放。借用结束，外层又能使用集合。**丢弃等候结果的 Future 不会自动撤销已提交的独立任务。** 所以程序保留分支结果，先执行 `jobs.shutdown().await`，最后才返回。

[`shutdown`](https://docs.rs/tokio/latest/tokio/task/struct.JoinSet.html#method.shutdown) 请求取消剩下的任务，持续收回它们直到集合清空。清理过程忽略任务结果和这时观察到的 panic。正常结束时集合本来就空。取消可以停止本地继续等待，却无法收回对端已经接收的 GET，服务端可能还在处理它。

**接着读**　[08 · 客户端放弃等待后写入还会继续吗][p08-cancel] · [22 · 区分业务超时与任务取消][p22-join-error] · [23 · 丢弃任务句柄后任务还会运行吗][p23-join]

<a id="cli"></a><a id="p07-cli"></a>

## 7　从第一行配置到最后一个退出码

[main.rs](https://github.com/jichen2002/rust-by-reading/blob/master/projects/07-httpcheck/src/main.rs) 使用 `#[tokio::main(flavor = "current_thread")]`。属性宏生成普通入口，创建运行时并驱动异步入口。网络等待能相互交错，所以一个线程也足以演示这组并发检查。启动时同步读一份小配置，全部检查完成后同步写报告，运行中的网络任务没有夹在这两个阻塞步骤里。

在 `Config::parse(&fs::read_to_string(path)?)?` 里，内层 `?` 从读文件的结果中取出 `String`。`&` 借用这份临时值，传参时可转换为 `&str`。外层 `?` 取出 `Config`，它已经拥有名字和 URL，原文本在这条语句后就能释放。[05 的反序列化][p05-parse] 同样通过类型决定怎样读 JSON。这里先得到 `FileConfig`，再检查服务名和目标地址，最后才交出可用于发请求的配置。

为什么 `main.rs` 能用 `Config::parse`，却不能直接写 `config.timeout`？Cargo 把同一个包里的 `lib.rs` 和 `main.rs` 编译成两个 crate。库里的 `pub use config::Config` 把类型公开在库根，`pub fn parse` 也允许外部调用。字段上的 `pub(crate)` 把访问限制在库里，因此 `run` 能读超时值，同包的命令行入口和集成测试仍须通过公开接口使用它。

`run(config, tokio::signal::ctrl_c()).await?` 先等候整批结果。`?` 只传播批次级错误，最终映射到退出码 `2`。若得到了 `Batch::Cancelled`，程序把取消消息写到标准错误，返回 `130`。`Batch::Finished(reports)` 则逐条写出报告。任何一项不健康都会把退出码改为 `1`，后续成功项不会再把它改回 `0`。

[网络测试](https://github.com/jichen2002/rust-by-reading/blob/master/projects/07-httpcheck/tests/checks.rs) 把这些约定变成可以观察的行为。测试服务先接住两条连接，暂缓答复，确认第三条没有到达。它先回复第二条，在第一条仍然等待时接收第三条。另一项测试让第一条完成、第二条等待，再交出停止信号，检查第二条连接关闭、第三条没有发出。另一条连接先交出状态码和响应头，承诺还有 10 个字节的正文，却迟迟不发送。客户端仍能及时返回健康，这就验证了检查的边界。整个过程只使用本机临时端口。

**接着读**　[22 · 从文本构造报价请求][p22-input]

<a id="local-io"></a>

## 8　样例服务如何在同一条连接上先读后写？

打开 [local_service.rs](https://github.com/jichen2002/rust-by-reading/blob/master/projects/07-httpcheck/examples/local_service.rs)。`listener.accept().await?` 交出 `(TcpStream, SocketAddr)`。第一个值移入新任务，第二个值由 `_` 忽略。`/slow` 分支等待 Tokio 计时器时，当前线程可以继续推进监听循环。

`tokio::io` 的三个扩展 trait 为具备基本读写能力的类型提供便捷方法。`use` 把这些 trait 引入作用域，Cargo 的 `io-util` 功能让它们可用。三个方法里，只有后两个需要等待。

| 源码里的调用 | 方法来自哪里 | 这一步交出什么 |
|---|---|---|
| `(&mut stream).take(4096)` | [AsyncReadExt](https://docs.rs/tokio/1/tokio/io/trait.AsyncReadExt.html#method.take) | 立即得到 `Take<&mut TcpStream>`，没有读取字节。请求行和所有头字段共用 4096 字节 |
| `reader.read_line(&mut line).await` | [AsyncBufReadExt](https://docs.rs/tokio/1/tokio/io/trait.AsyncBufReadExt.html#method.read_line) | `io::Result<usize>`。成功时把文本追加到 `line`，返回本次读入的字节数 |
| `stream.write_all(response.as_bytes()).await` | [AsyncWriteExt](https://docs.rs/tokio/1/tokio/io/trait.AsyncWriteExt.html#method.write_all) | `io::Result<()>`。全部写出时得到 `Ok(())`，中途出错仍可能已写出部分字节 |

和 [04 的同步 `BufRead::read_line`][p04-buffer] 一样，复用同一个 `String` 时要先 `clear()`。同步版本在方法返回时就拿到结果，Tokio 版本先给出 Future，等待数据时可以挂起。这里的 `"\r\n"` 是两个字节，代表请求头结束。若还没见到空行就读到 0，可能是对端结束发送，也可能是 `take` 的额度耗尽，样例会直接结束这条连接。

`take` 按值接收调用者。若写 `stream.take(4096)`，移走的是连接本身。现在交出的是一个可变引用，`BufReader` 最后一次使用之后，这次借用可以结束。写响应时仍能借用原连接，正好对应 [02 的最后使用点][p02-last-use]。

再看测试里的两个同名调用。向 `TcpStream` 写响应使用上表的异步 `write_all`。准备子进程配置时，`File` 用的是标准库 `std::io::Write::write_all`，直接返回结果。测试通过 `spawn_blocking` 把等待子进程的 `Command::output` 放到阻塞线程上，当前运行时才能接收并回复子进程发来的请求。若直接在唯一的运行时线程上同步等子进程，就会耽误处理它正在等待的响应。

**接着读**　[20 · 一次写不完，进度留在哪里][p20-partial]

### 核对接口

- [Rust Reference 中的 await 表达式](https://doc.rust-lang.org/reference/expressions/await-expr.html) 解释从 `IntoFuture` 到轮询的步骤。[异步块](https://doc.rust-lang.org/reference/expressions/block-expr.html#async-blocks) 说明捕获方式与返回边界。
- [RequestBuilder::send](https://docs.rs/reqwest/0.12/reqwest/struct.RequestBuilder.html#method.send) 和 [ClientBuilder::timeout](https://docs.rs/reqwest/0.12/reqwest/struct.ClientBuilder.html#method.timeout) 给出请求的返回类型与超时范围。
- [Tokio 的 select!](https://docs.rs/tokio/latest/tokio/macro.select.html) 说明轮询顺序与取消。[JoinSet::join_next](https://docs.rs/tokio/latest/tokio/task/struct.JoinSet.html#method.join_next) 给出嵌套结果与取消安全保证。

[lookup]: ../../READING.md#lookup
[p02-last-use]: ../02-minigrep/GUIDE.md#last-use
[p04-buffer]: ../04-tail/GUIDE.md#buffer
[p05-parse]: ../05-slowlog/GUIDE.md#parse
[p06-capture]: ../06-pargrep/GUIDE.md#capture
[p06-order]: ../06-pargrep/GUIDE.md#order
[p06-static]: ../06-pargrep/GUIDE.md#static
[p06-tasks]: ../06-pargrep/GUIDE.md#tasks
[p08-cancel]: ../08-kvserve/GUIDE.md#cancel
[p08-http]: ../08-kvserve/GUIDE.md#http
[p08-response]: ../08-kvserve/GUIDE.md#response
[p12-layers]: ../12-middleware/GUIDE.md#layers
[p19-local]: ../19-mini-executor/GUIDE.md#local
[p19-submit]: ../19-mini-executor/GUIDE.md#submit
[p19-yield-once]: ../19-mini-executor/GUIDE.md#yield-once
[p20-partial]: ../20-mini-reactor/GUIDE.md#partial
[p20-reactor]: ../20-mini-reactor/GUIDE.md#reactor
[p22-input]: ../22-mini-service/GUIDE.md#input
[p22-join-error]: ../22-mini-service/GUIDE.md#join-error
[p22-service]: ../22-mini-service/GUIDE.md#service
[p22-tasks]: ../22-mini-service/GUIDE.md#tasks
[p23-join]: ../23-mini-tracing/GUIDE.md#join
[p23-propagation]: ../23-mini-tracing/GUIDE.md#propagation
[r-cancel]: ../../READING.md#r-cancel
[r-limits]: ../../READING.md#r-limits
[r-network]: ../../READING.md#r-network
[r-poll]: ../../READING.md#r-poll
[r-tasks]: ../../READING.md#r-tasks
