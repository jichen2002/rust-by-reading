## 一条连接还在等，另一条为什么可以先结束？

**相关路线**　[Future 与唤醒][r-poll] · [同步与异步 IO][r-network] · [符号与库速查][lookup]

假设第一个客户只发送 `a`，读到回显后保持连接不动。第二个客户随后发来 `echo 青山\n` 并关闭发送方向。第二个可以先拿齐结果并退出，过一会第一个再发 `b` 也能得到答复。[回环测试](https://github.com/jichen2002/rust-by-reading/blob/master/projects/20-mini-reactor/tests/cli.rs) 就按这个顺序运行。

先看 [`main.rs`](https://github.com/jichen2002/rust-by-reading/blob/master/projects/20-mini-reactor/src/main.rs) 如何让测试连得上服务。端口 `0` 让系统挑一个可用端口。`listener.local_addr()?` 取回实际地址，`writeln!` 打印它，`out.flush()?` 在进入等待循环前把缓冲的输出交给下层。测试用 `BufReader` 只读第一行就能发起连接。若先等子进程结束再读地址，双方会一直等到服务超时。

<a id="reactor"></a>

### 1　同名的两种 Poll

从 [lib.rs](https://github.com/jichen2002/rust-by-reading/blob/master/projects/20-mini-reactor/src/lib.rs) 的 `use mio::{…, Poll as Reactor, …}` 读起。`as` 在导入路径中给类型换一个本地名字，避免与 `std::task::Poll` 冲突。

| 表达式 | 属于谁 | 回答的问题 |
|---|---|---|
| `reactor.poll(&mut events, Some(wait))` | `mio::Poll` | 哪些注册过的 IO 对象值得再试？可以阻塞当前线程等事件 |
| `Pin::new(&mut *task).poll(&mut cx)` | 标准库 `Future` | 这条回显任务能否完成？返回 `Poll<io::Result<u64>>` |

`mio` 的 `net` 功能提供非阻塞 TCP 类型，`os-poll` 提供事件队列。在 Linux 上可把 `registry().register`、`reregister`、`deregister` 理解成向 epoll 添加、修改和删除关注项，`Poll::poll` 对应等待一批事件。其他平台可以有不同实现。应用程序给每个来源一个 `Token` 用于回查，不需要把 Linux 文件描述符当作任务 ID。

先以 `Token(0)` 注册监听器，关注 `Interest::READABLE`。系统报告监听器可读，意味着可以试着 `accept`。一次事件后可能已有多条连接，需要一直取到 `WouldBlock` 或达到目标。每接受一个连接就创建 `Echo`，给它一个递增编号，登记可读事件，主动安排第一次轮询。达到连接数就撤销监听器注册，仍继续处理已有连接。

注意 `event.token()` 只决定找到谁。就绪事件可能过时或是虚假通知，即使系统报告可读，下一次 `read` 仍可能得到 `WouldBlock`。最终状态由非阻塞操作的结果决定。

**回看**　[07 · 构造 Future 后由谁驱动][p07-future]

<a id="partial"></a>

### 2　为什么不直接 write_all

[echo.rs](https://github.com/jichen2002/rust-by-reading/blob/master/projects/20-mini-reactor/src/echo.rs) 让每个 `Echo` 持有一份固定缓冲区。`buffer[start..end]` 永远代表已读但还没写回的字节。`start == end` 才会发起新的读取，所以无法写出时也不会继续累积数据。

假设只读到了 `echo ` 这 5 字节，第一次写只成功 2 字节。实际分段由 TCP 和系统缓冲区决定，下表是一种可能的轨迹。

| 结果 | start | end | 下一步 |
|---|---:|---:|---|
| `read` 得到 `Ok(5)` | 0 | 5 | 尝试发送 `echo ` |
| `write` 得到 `Ok(2)` | 2 | 5 | 只发 `ho ` |
| `write` 得到 `WouldBlock` | 2 | 5 | 保存唤醒器，关注可写 |
| 重新轮询，写完余下 3 字节 | 5 | 5 | 可以覆盖整块缓冲区 |
| `read` 得到 `WouldBlock` | 5 | 5 | 保存唤醒器，关注可读 |

`write_all` 内部会多次调用 `write`。如果写出一部分后再遇到 `WouldBlock`，调用方仅从最终错误拿不到累计写了多少字节。用原切片重试就可能重复发送前缀。本例每次拿回 `Ok(n)` 都立即推进偏移量。下面用长度有限的目标切片复现短写，不依赖特定 TCP 分段。

```rust
use std::io::Write;

let source = b"echo ";
let mut room = [0; 2];
let n = (&mut room[..]).write(source).unwrap();
assert_eq!(n, 2);
assert_eq!(&room, b"ec");
assert_eq!(&source[n..], b"ho ");
```

读缓冲区非空时 `read` 的 `Ok(0)` 表示接收方向 EOF。此时待写区已空，`Poll::Ready(Ok(written))` 交出本连接累计写入值。非空待写区上的 `write` 返回 `Ok(0)` 则没有进展，服务把它作为 `WriteZero` 报错。`Interrupted` 可以重试，其余故障通过 `Poll::Ready(Err(e))` 返回。

`self: Pin<&mut Self>` 说明执行器提供固定的可变引用。这里 `Echo` 内只有普通字段，没有内部自引用，满足 `Unpin`，因此可用 `get_mut` 取得 `&mut Echo`。编译器知道 `stream` 和 `buffer` 是互不重叠的字段，允许同时可变借用 socket 和缓冲区来读入。

**回看**　[07 · 同一条连接怎样先读后写][p07-local-io]

<a id="reborrow"></a><a id="p20-reborrow"></a>

#### `&mut *task` 为什么先解引用再借用？

`tasks.get_mut(&id)` 返回 `Option<&mut Echo>`，`expect` 取出已有的可变引用。`*task` 指定所借的那个 `Echo` 所在的位置，`&mut *task` 再从那里借出一份使用时间更短的可变引用，类型仍是 `&mut Echo`。这和 [13 重借用写入器][p13-reborrow] 用的是同一条规则。

此处 `Pin::new` 按值接收指针参数。把临时借用交给它，`poll` 返回后，原来的 `task` 还能在 `Pending` 分支调用 `interest()`，或在 `Ready` 分支取出 `&mut task.stream` 注销连接。

用 [`ready`](https://doc.rust-lang.org/std/future/fn.ready.html) 构造一个首次轮询就能返回整数的 Future。它不依赖唤醒，所以可以沿用 [19 的 `Waker::noop()`][p19-pin]。第一次轮询后，通过原引用把已经完成的 Future 换成一个新的，再轮询新值。

```rust
use std::future::{Future, ready};
use std::pin::Pin;
use std::task::{Context, Poll, Waker};

let mut item = ready(7);
let task = &mut item;
let mut cx = Context::from_waker(Waker::noop());
assert_eq!(Pin::new(&mut *task).poll(&mut cx), Poll::Ready(7));
*task = ready(8);
assert_eq!(Pin::new(task).poll(&mut cx), Poll::Ready(8));
```

只改第一次调用，直接传 `task`。在这个泛型调用中，移走的是可变引用本身，后面的赋值就不能再用它。最后一次调用之后没有别的使用，因此正例中最后一次可以直接传 `task`。

```compile_fail,E0382
use std::future::{Future, ready};
use std::pin::Pin;
use std::task::{Context, Poll, Waker};

let mut item = ready(7);
let task = &mut item;
let mut cx = Context::from_waker(Waker::noop());
assert_eq!(Pin::new(task).poll(&mut cx), Poll::Ready(7));
*task = ready(8); // E0382，上一行已移走 task
assert_eq!(Pin::new(task).poll(&mut cx), Poll::Ready(8));
```

<a id="waker"></a>

### 3　操作系统事件怎样找到 Future

把第一个客户发完 `a` 之后的等待拆成五步。

1. `Echo::poll` 已回显 `a`，继续读得到 `WouldBlock`。它克隆 `cx.waker()` 存入 `waiter: Option<Waker>`，返回 `Pending`。不能把 `&Context` 直接保存下来，那是本轮短暂的借用。
2. 外层比较 `task.registered` 和 `task.interest()`。如果从等写切换到等读，就通过 `reregister` 修改关注项。没有变化则保留原来的注册。
3. 第二个客户先到，事件循环只处理监听器和第二条连接的事件。第一个连接的 `Echo` 仍在表中，`waiter` 不会因为别的连接就绪而被取走。
4. 第一个客户再发 `b`。事件携带它的编号，`tasks.get_mut(&id)` 找到原任务。`task.waiter.take()` 把 `Some(waker)` 移出来，原处留下 `None`。同一轮多条重复通知只会取到一次。
5. `waker.wake()` 调用本项目的 `Ticket::wake`，把编号推入就绪队列。稍后调度循环才会再调用 `poll`，从上次的偏移量继续。连接完成后移除任务，迟到的事件查不到旧编号便被忽略。

`Arc<Mutex<Vec<Token>>>` 让满足线程安全约束的标准库 Waker 共享一份就绪队列。本项目所有唤醒操作都在同一事件循环线程中发出。若扩展成任意外部线程也能唤醒，仅写入队列不够，还需要用 [mio::Waker](https://docs.rs/mio/latest/mio/struct.Waker.html) 等机制打断可能正在阻塞的 OS 等待。这里使用的是 `std::task::Waker`。

**回看**　[19 · 唤醒句柄如何让任务重新入队][p19-wake] · [19 · 为什么等网络时不能一直自唤醒][p19-slot]

**接着读**　[21 · 唤醒早于 `Pending` 时怎样记录][p21-states] · [21 · 多线程任务怎样生成 `Waker`][p21-wake]

<a id="budget"></a>

### 4　没读完就停，下一次通知从哪里来

在边缘触发式通知下，若仍有未取完的数据，不能假定内核会再通知一次。另一方面，持续高速发送的客户也可能一直没有 `WouldBlock`，把整个事件循环占住。代码给每条连接每轮最多 32 次读写尝试，区分两种 `Pending`。

| 暂停原因 | 怎样恢复 | 等待策略 |
|---|---|---|
| 系统暂时无法读写 | 保存 Waker，由后续 OS 事件触发 | 没有其他就绪任务时阻塞等待 |
| 本轮尝试次数已用尽 | `wake_by_ref` 主动把自己排入下一轮 | 带零超时取一次已有系统事件后继续 |

`std::mem::take(&mut *ready.lock().unwrap())` 先锁住队列，解引用守卫，取走当前 `Vec<Token>` 并留下空向量。分号处临时锁守卫释放，随后才能安全轮询。若拿着锁轮询，自唤醒也会请求同一把锁，线程就会把自己锁住。新入队的任务进入下一轮，当前批次的其他连接都有机会先运行。

没有就绪任务时，`limit.saturating_sub(start.elapsed())` 得到整批剩余时间，作为阻塞等待的上限。超时不会因中间出现事件而重新开始。测试里的 512 KiB 样本超过单轮最多能读写的容量，能检查多轮推进后的字节完整性。

**接着读**　[21 · 跟踪同一任务的四轮轮询][p21-poll]

可核对 [mio 的可移植性和就绪语义](https://docs.rs/mio/latest/mio/struct.Poll.html#portability)、[Linux epoll(7)](https://man7.org/linux/man-pages/man7/epoll.7.html)、[Write::write](https://doc.rust-lang.org/std/io/trait.Write.html#tymethod.write)、[Option::take](https://doc.rust-lang.org/std/option/enum.Option.html#method.take) 和 [Future::poll](https://doc.rust-lang.org/std/future/trait.Future.html#tymethod.poll)。

[lookup]: ../../READING.md#lookup
[p07-future]: ../07-httpcheck/GUIDE.md#future
[p07-local-io]: ../07-httpcheck/GUIDE.md#local-io
[p13-reborrow]: ../13-logmacro/GUIDE.md#reborrow
[p19-pin]: ../19-mini-executor/GUIDE.md#pin
[p19-slot]: ../19-mini-executor/GUIDE.md#slot
[p19-wake]: ../19-mini-executor/GUIDE.md#wake
[p21-poll]: ../21-mini-runtime/GUIDE.md#poll
[p21-states]: ../21-mini-runtime/GUIDE.md#states
[p21-wake]: ../21-mini-runtime/GUIDE.md#wake
[r-network]: ../../READING.md#r-network
[r-poll]: ../../READING.md#r-poll
