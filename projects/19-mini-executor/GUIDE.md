## 一个任务说“稍后再来”，谁负责记住它？

**相关路线**　[任务与所有权][r-tasks] · [Future 与唤醒][r-poll] · [跨任务追踪][r-trace] · [符号与库速查][lookup]

<a id="submit"></a>

从 [main.rs](https://github.com/jichen2002/rust-by-reading/blob/master/projects/19-mini-executor/src/main.rs) 的 `executor.spawn(async move { … })` 开始。这里的 `spawn` 是本项目的普通方法，只把任务放入向量。读完输入后，`executor.run()` 才在当前线程轮询它们。[07 中 Tokio 的 `spawn`][p07-tasks] 提交后就可以由运行时独立调度。这里如果第二行格式错误，`parse(&line, i + 1)?` 会提前退出 `main`，第一份任务连第一页也没打印。

<a id="yield-once"></a>

### 1　先跟随 draft 的第一页

输入 `draft 3` 经 `parse` 得到 `(&str, u16)`。`name` 指向当前行，`to_owned()` 复制出一个 `String` 供异步块持有，`pages` 则是可以直接复制的整数。`#[derive(Default)]` 让 `Executor::default()` 从空任务向量开始，`YieldOnce::default()` 从 `yielded == false` 开始。两次派生都按字段类型调用 `Default::default()`。

`for page in 1..=pages` 包含最后一页。第一页的输出记录已放入向量，执行到 `YieldOnce::default().await` 时，编译器生成的外层 Future 会去轮询这个手写的小 Future。

| 这次轮询看到的 `yielded` | 动作 | `poll` 返回值 | 外层任务 |
|---|---|---|---|
| `false` | 改成 `true`，通知执行器再排一次 | `Poll::Pending` | 保存循环进度，交还控制权 |
| `true` | 不再发通知 | `Poll::Ready(())` | `.await` 得到 `()`，进入下一页 |

`type Output = ()` 是 `Future` 的关联类型。`Poll<Self::Output>` 是一次尝试的返回类型，额外表达“还没完成”。收到 `Ready` 之后不能假定可以再次轮询这个 Future。进入下一页后遇到的 `YieldOnce::default()` 会构造全新的状态。

主循环只看外层 Future。对于三份样本，数字是从零开始的任务编号。

| 刚刚轮询 | 本轮新增记录 | 返回 | 结束时队列 |
|---|---|---|---|
| 尚未开始 | 无 | 无 | 0、1、2 |
| 0 | draft 1/3 | Pending | 1、2、0 |
| 1 | memo 1/2 | Pending | 2、0、1 |
| 2 | bill 1/1 | Ready | 0、1 |
| 0 | draft 2/3 | Pending | 1、0 |
| 1 | memo 2/2 | Ready | 0 |
| 0 | draft 3/3 | Ready | 空 |

一个 `poll` 可以执行很多普通语句。只有遇到尚未就绪的子计算并把 `Pending` 传出去，其他任务才有机会在本线程运行。删掉让出操作，第一份就会连打三页。若在任务中阻塞等待一秒，本线程里所有其他任务也要等。

**回看**　[07 · 构造 Future 后由谁驱动][p07-future] · [17 · 条件变量返回后还要重查状态][p17-wait]

<a id="pin"></a>

### 2　为什么队列里存编号，任务里还要有 Pin

打开 [lib.rs](https://github.com/jichen2002/rust-by-reading/blob/master/projects/19-mini-executor/src/lib.rs) 的 `Task<'a>` 别名，从内向外读 `Pin<Box<dyn Future<Output = ()> + 'a>>`。

| 部分 | 在这里解决什么问题 |
|---|---|
| `dyn Future<Output = ()>` | 不同异步块有不同的匿名类型，用同一个接口轮询 |
| `+ 'a` | 任务可以持有借用，被借数据必须满足该任务对象的有效期要求 |
| `Box` | 拥有具体 Future，向量只需要存放大小已知的句柄 |
| `Pin` | 限制通过安全接口移走需要地址稳定的被指向值 |

异步函数暂停时可能保存对内部其他字段的借用。`Box::pin(task)` 先把任务放进固定的堆位置，再交给执行器。移动这个句柄或扩容向量不会移动堆上的任务。`task.as_mut()` 从固定的拥有型句柄取得一次 `Pin<&mut dyn Future<…>>`，正好满足 `poll` 的接收者类型。`Pin` 约束的是被指向的值，也不禁止在原地安全地修改状态。

`YieldOnce` 只有一个布尔字段，自动实现 `Unpin`。所以 `poll(mut self: Pin<&mut Self>, …)` 里能直接改 `self.yielded`。`mut self` 允许可变地使用这份句柄。对于任意未知的 Future，不能假设它也能这样取出或移动。

下面用标准库演示把句柄移进向量后继续轮询。这里的异步块立即完成，因而可以使用不做任何事的 Waker。

```rust
use std::future::Future;
use std::task::{Context, Poll, Waker};

let task = Box::pin(async { 3_u32 });
let before = task.as_ref().get_ref() as *const _;
let mut tasks = vec![task];
assert_eq!(before, tasks[0].as_ref().get_ref() as *const _);
let mut cx = Context::from_waker(Waker::noop());
assert_eq!(tasks[0].as_mut().poll(&mut cx), Poll::Ready(3));
```

**接着读**　[20 · 再借用一次，保留原来的任务引用][p20-reborrow] · [23 · 每次轮询结束时恢复原有上下文][p23-instrument]

<a id="wake"></a><a id="p19-wake"></a>

### 3　从一次 wake 回到下一次 poll

`Wake` 是标准库提供的 trait，`Ticket` 实现它。每个编号对应一个 `Arc<Ticket>`。`Waker::from(Arc::clone(ticket))` 把具体的唤醒逻辑交给标准库包装，`Context::from_waker(&waker)` 再把本轮通知方式借给 Future。这样不必手写底层的裸指针和虚表。

1. `wake(self: Arc<Self>)` 消耗一个引用计数句柄。`wake_by_ref(self: &Arc<Self>)` 只借用句柄。`YieldOnce` 从 `cx.waker()` 获得 `&Waker`，当场调用后者。
2. `queued.swap(true, Ordering::AcqRel)` 原子地写入新值并返回旧值。旧值是 `false` 的通知者才发送编号。多个唤醒可以对应一次后续轮询。交换采用获取与释放语义，让通知前的更新可以传递给后续取走标记的一方。
3. `ready.recv()` 从标准库通道取出一个编号。暂时没有通知时，执行器线程在这里等待。不会反复遍历所有任务询问“现在好了吗”。
4. `slots[id]` 中的 `Some((task, ticket))` 表示任务还在。执行器先清除排队标记，再轮询。顺序若反过来，`YieldOnce` 在轮询期间发出的通知会误以为自己还在队列里，于是没有下一次轮询。
5. `Ready` 令槽位变成 `None`。保留下标可以让旧的 Waker 安全失效，`let Some(…) = … else { continue; };` 直接跳过过期编号。最后一个任务完成就退出，无须等所有外部 Waker 被释放。

**接着读**　[20 · 从就绪事件找到要唤醒的任务][p20-waker] · [21 · 给唤醒凭证多套一层 `Arc` 为什么报错][p21-ticket] · [21 · 多线程任务怎样生成 `Waker`][p21-wake]

<a id="slot"></a>

#### 解构时借了两个字段，怎么还能清空槽位？

在 [01 · 拆开统计结果][p01-tuple] 中，模式直接接收元组。这里要拆开一份可变借用。沿 `let Some((task, ticket)) = &mut slots[id] else { … };` 逐层读。匹配右侧的可变引用时，Rust 会沿引用检查 `Some` 和元组模式，未显式指定绑定方式的字段名在这里也按可变引用绑定。可核对 [Rust Reference 的默认绑定方式](https://doc.rust-lang.org/reference/patterns.html#binding-modes)。

| 位置 | 类型 | 本轮最后一次使用 |
|---|---|---|
| `ticket` | `&mut Arc<Ticket>` | `Arc::clone(ticket)` 临时借用句柄，给 `Waker` 一份独立持有的强引用 |
| `task` | `&mut Task<'a>` | `task.as_mut().poll(&mut context)` 借出固定的可变引用，本次轮询完成后不再使用 |

把元组简化成两个字符串，仍然能看到 [02 的最后使用点][p02-last-use]。两份借用都用完就可以清空槽位。

```rust
let mut slot = Some((String::from("draft"), String::from("ready")));
let Some((name, state)) = &mut slot else { unreachable!() };
state.push('!');
assert_eq!(name, "draft");
slot = None;
assert!(slot.is_none());
```

只把读取 `name` 的断言移到清空之后。`None` 会替换并销毁原来的元组，编译器拒绝覆盖仍被借用的槽位。

```compile_fail,E0506
let mut slot = Some((String::from("draft"), String::from("ready")));
let Some((name, state)) = &mut slot else { unreachable!() };
state.push('!');
slot = None; // E0506，后面还要使用第一个字段的借用
assert_eq!(name, "draft");
assert!(slot.is_none());
```

两个例子都直接构造了 `Some`，所以用 `unreachable!()` 标记不应到达的分支。如果真走到这里，宏会触发 panic。真实执行器会收到旧通知，遇到 `None` 就执行 `continue`，继续取编号。

`Pending` 不会自动重新入队。这里的每次自唤醒对应实际的一页进展。等待网络时，若每次返回 `Pending` 都立刻自唤醒，却没有新数据，就会形成忙等。[20 · 就绪事件和唤醒][p20-waker]用操作系统事件决定何时通知。

<a id="local"></a>

### 4　哪些值能留在本地

`async move` 按值捕获名字和页数，也按值捕获 `output: &RefCell<Vec<String>>` 这份引用。引用指向 `main` 中的 `printed`，因此任务无需 `'static`。`run(self)` 在返回前消耗执行器并释放任务，后续才能用 `printed.into_inner()` 取走向量。

和 [10 中的目录节点][p10-borrow] 一样，`RefCell::borrow_mut()` 在运行时检查是否存在冲突借用，返回守卫。`output.borrow_mut().push(…)` 的临时守卫在语句末尾释放。若把守卫保存到下一次 `.await` 之后，另一任务就可能在此期间借用失败并 panic。单线程也要关心暂停点。

`Executor::spawn` 没有 `Send` 约束。测试 `another_thread_can_wake_a_local_future` 把克隆出的 `Waker` 交给另一个线程，真正的 Future 和它借用的 `Cell` 仍然由原线程轮询。把通知发回来和把任务本身搬过去是两件独立的事。

**回看**　[07 · `async move` 怎样把环境交给任务][p07-tasks]

**接着读**　[21 · 哪些任务可以跨工作线程调度][p21-future] · [23 · 每次轮询结束时恢复原有上下文][p23-instrument]

可核对 [Future::poll](https://doc.rust-lang.org/std/future/trait.Future.html#tymethod.poll)、[Pin 与 Unpin](https://doc.rust-lang.org/std/pin/)、[Wake](https://doc.rust-lang.org/std/task/trait.Wake.html)、[Waker::wake](https://doc.rust-lang.org/std/task/struct.Waker.html#method.wake)、[AtomicBool::swap](https://doc.rust-lang.org/std/sync/atomic/struct.AtomicBool.html#method.swap) 和 [Receiver::recv](https://doc.rust-lang.org/std/sync/mpsc/struct.Receiver.html#method.recv)。

[lookup]: ../../READING.md#lookup
[p01-tuple]: ../01-textstat/GUIDE.md#tuple
[p02-last-use]: ../02-minigrep/GUIDE.md#last-use
[p07-future]: ../07-httpcheck/GUIDE.md#future
[p07-tasks]: ../07-httpcheck/GUIDE.md#tasks
[p10-borrow]: ../10-treefs/GUIDE.md#borrow
[p17-wait]: ../17-bounded-queue/GUIDE.md#wait
[p20-reborrow]: ../20-mini-reactor/GUIDE.md#reborrow
[p20-waker]: ../20-mini-reactor/GUIDE.md#waker
[p21-future]: ../21-mini-runtime/GUIDE.md#future
[p21-ticket]: ../21-mini-runtime/GUIDE.md#ticket
[p21-wake]: ../21-mini-runtime/GUIDE.md#wake
[p23-instrument]: ../23-mini-tracing/GUIDE.md#instrument
[r-poll]: ../../READING.md#r-poll
[r-tasks]: ../../READING.md#r-tasks
[r-trace]: ../../READING.md#r-trace
