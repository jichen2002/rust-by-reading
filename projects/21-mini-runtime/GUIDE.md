## 一个任务什么时候应该再跑一轮？

**相关路线**　[线程与关闭][r-threads] · [任务与所有权][r-tasks] · [Future 与唤醒][r-poll] · [跨任务追踪][r-trace] · [符号与库速查][lookup]

在仓库根目录运行 `cargo run -q -p mini-runtime < projects/21-mini-runtime/fixtures/batches.txt`。第一批数据是 `api 24 312 160`。两条线程可以轮流处理这个任务，主线程最终收到的和是 496。一个任务交给下一条线程之前，上一条线程保存的局部变量去了哪里？

<a id="future"></a><a id="p21-future"></a>

### 1. 从 sum(values) 到任务表

先跟着 [`main.rs`](https://github.com/jichen2002/rust-by-reading/blob/master/projects/21-mini-runtime/src/main.rs) 把 `api 24 312 160` 分成两部分。`fields.next().ok_or_else(invalid)?` 取出第一个词，`to_owned()` 让主线程保留一个独立的 `String`。剩余的词按下面的顺序变成数字。

| 表达式 | 类型 | 发生的事 |
|---|---|---|
| `fields.map(str::parse::<u64>)` | 每项为 `Result<u64, std::num::ParseIntError>` 的迭代器 | 传入函数项，等下一步索取元素时，才依次用每个 `&str` 调用 `parse` |
| `.collect::<Result<Vec<_>, _>>()` | `Result<Vec<u64>, std::num::ParseIntError>` | 全部成功得到 `Ok(vec![24, 312, 160])`，遇到第一个错误就停止 |
| `.map_err(…)?` | `Vec<u64>` | 失败时忽略原解析错误，生成带行号的 `io::Error` 并从 `main` 返回 |

对于单独一行 `api`，没有词可供解析，也没有解析错误。收集成功后，`values.is_empty()` 才把这一行判为无效。对照 [05 中保留错误与跳过错误的区别][p05-collect]，这里不能跳过坏数字，否则会把不完整的总和当成正常结果。

看看 `main.rs` 中的 `async fn sum(values: Vec<u64>) -> u128`。调用 `sum(values)` 就把向量移进一个具体的、由编译器生成的 Future。函数体暂时还没开始累加。`-> u128` 描述的是异步计算完成时的结果，调用表达式本身产生的类型实现了 `Future<Output = u128>`。

`Runtime::spawn<F>` 接管这个 Future 并返回 `Receiver<F::Output>`。约束里的 `F: Future + Send + 'static` 要求它可以在线程间转交且不依赖短期借用。`F::Output: Send + 'static` 对送回主线程的值单独提出约束。此次调用的 `F::Output` 就是 `u128`。

按顺序读 `spawn` 中包装任务的步骤。

| 表达式 | 这一步解决的问题 |
|---|---|
| `mpsc::channel()` | 为当前结果准备一对端点。主线程只留下接收端 |
| `async move { … }` | 外层 Future 拥有 `sender` 和具体的 `future`。完成时发出计算值，外层本身返回 `()` |
| `Box::pin(…)` | 把外层 Future 放到堆中并固定目标。调度时可以搬动拥有它的指针 |
| `Job` | `Pin<Box<dyn Future<Output = ()> + Send + 'static>>`，不同具体类型经 trait 对象统一存放，调用 `poll` 时动态分发 |
| `state.tasks.insert(…)` | 任务表拥有待轮询的 Future，队列里只有数字 ID。重复通知不需要复制 Future |

为什么多了一层 `Pin`？异步函数挂起时会保存下一轮还要使用的局部状态，其中可能包含指向自身其他字段的借用。普通指针允许调用者把目标换出移走。固定指针配合 `!Unpin` 类型的规则，约束安全接口不能随意挪走目标。在这里跨线程移动的是 `Pin<Box<…>>` 句柄。是否允许跨线程由 `Send` 决定，与是否固定是两条不同的约束。

对照 [06 中的线程池任务][p06-job]。那里工作线程取出的 `FnOnce` 闭包只调用一次。这里同一次计算可能多次返回 `Pending`，执行器需要把还没完成的 Future 保存好，等下一次通知。

**对照阅读**　[19 · 单线程执行器能借哪些局部数据][p19-local] · [23 · 下一轮换线程，怎样检查上下文][p23-migration]

<a id="poll"></a>

### 2. 跟踪 api 的四轮 poll

工作线程从 `claim` 拿到 `(id, future)`。`future.as_mut()` 产生固定的可变借用，`Context::from_waker(&waker)` 构造本轮上下文，随后调用 `future.as_mut().poll(&mut cx)`。上下文中的 `Waker` 告诉任务如何申请下一次轮询。`poll` 的返回值是 `Poll<()>`，可取 `Pending` 或 `Ready(())`。

`YieldOnce(bool)` 是一个只有一个字段的元组结构体。`#[derive(Default)]` 让它从 `false` 开始。第一轮 `poll` 把标志改成 `true`，调用 `cx.waker().wake_by_ref()`，再返回 `Pending`。第二轮就返回 `Ready(())`。这个小类型只保存一个布尔值，自动满足 `Unpin`，可以通过 `Pin<&mut Self>` 修改该字段。

| 顶层任务轮次 | sum 从哪里继续 | 新的 total | 本轮结束 |
|---|---|---:|---|
| 1 | 取到 24，创建第一个 `YieldOnce` | 24 | 第一次等待返回 `Pending` |
| 2 | 第一个让出操作完成，取到 312 | 336 | 第二个让出操作返回 `Pending` |
| 3 | 第二个让出操作完成，取到 160 | 496 | 第三个让出操作返回 `Pending` |
| 4 | 第三个让出操作完成，循环结束 | 496 | 外层发送 496，返回 `Ready(())` |

所有嵌套的 `.await` 共享一次顶层任务的推进过程。被等待的 Future 如果在当前轮就绪，外层会继续向下执行，直到另一次等待确实挂起或者整个任务完成。把 `.await` 读作“一定切换线程”会误判这里的控制流。

下面用标准库中已经就绪的 Future 单独查看一次 `poll`。`Waker::noop()` 忽略所有通知，这个例子已经知道第一轮必然能完成，才可以这样写。

```rust
use std::future::{Future, ready};
use std::task::{Context, Poll, Waker};

let mut job = Box::pin(ready(496_u128));
let mut cx = Context::from_waker(Waker::noop());
assert_eq!(job.as_mut().poll(&mut cx), Poll::Ready(496));
```

**回看**　[20 · 用完预算时怎样安排下一轮][p20-budget]

<a id="wake"></a><a id="p21-wake"></a>

### 3. 唤醒来早了怎么办？

这里最容易遗漏的顺序发生在第一轮。`YieldOnce` 先调用 `wake_by_ref`，执行器随后才知道这一轮返回了 `Pending`。如果唤醒时直接把任务塞回队列，别的线程可能提前取到正在运行的任务。如果发现任务还在运行就丢弃唤醒，随后又会永远等不到下一次机会。

先看 [`worker` 构造通知句柄的两步](https://github.com/jichen2002/rust-by-reading/blob/master/projects/21-mini-runtime/src/lib.rs)。`Arc::new(Ticket { … })` 的返回值已经是 `Arc<Ticket>`。下一行 `Waker::from(ticket)` 直接取走这份句柄，因为 `Ticket` 实现了标准库的 `Wake`。再由 `Context::from_waker(&waker)` 把它借给本轮轮询。

[19 的执行器][p19-wake] 还要在槽位里保留句柄，所以传给 `Waker::from` 的是 `Arc::clone(ticket)`。克隆后得到另一个指向同一对象的 `Arc<Ticket>`，类型没有多一层。

**回看**　[20 · 从就绪事件找到要唤醒的任务][p20-waker]

<a id="ticket"></a>

#### 多包一层 Arc 会怎样？

下面把调度器简化成一条标准库通道。`Ticket` 的第一个字段 `self.0` 是发送端，`wake` 发送任务编号 7。接收端 `rx` 读到 7，就能确认 `Waker` 确实调用了这个实现。

```rust
use std::sync::{Arc, mpsc};
use std::task::{Wake, Waker};

struct Ticket(mpsc::Sender<usize>);
impl Wake for Ticket {
    fn wake(self: Arc<Self>) {
        self.0.send(7).unwrap();
    }
}

let (tx, rx) = mpsc::channel();
let ticket = Arc::new(Ticket(tx));
let waker = Waker::from(ticket);
waker.wake();
assert_eq!(rx.recv(), Ok(7));
```

只改转换那一行。`Waker` 可以从 `Arc<W>` 构造，要求 `W: Wake + Send + Sync + 'static`。现在 `W` 被推断成了 `Arc<Ticket>`，而我们只给 `Ticket` 实现了 `Wake`，因此编译器报告 E0277。

```compile_fail,E0277
use std::sync::{Arc, mpsc};
use std::task::{Wake, Waker};

struct Ticket(mpsc::Sender<usize>);
impl Wake for Ticket {
    fn wake(self: Arc<Self>) {
        self.0.send(7).unwrap();
    }
}

let (tx, rx) = mpsc::channel();
let ticket = Arc::new(Ticket(tx));
let waker = Waker::from(Arc::new(ticket)); // 得到 Arc<Arc<Ticket>>，内层类型不满足 Wake
waker.wake();
assert_eq!(rx.recv(), Ok(7));
```

**回看**　[19 · 唤醒句柄如何让任务重新入队][p19-wake]

<a id="states"></a>

#### 唤醒时任务在哪个状态？

回到实际的 `Ticket`。按值调用 `wake` 会消耗这份句柄，`wake_by_ref` 则借用它。两条路径都尝试通过 `Weak<Shared>` 找到调度器，再处理这个任务 ID 的状态。

| 当前状态 | Future 归谁持有 | 收到唤醒 | 下一步 |
|---|---|---|---|
| `Queued` | 表中有值，队列有一个 ID | 合并到已有机会 | `claim` 取走 Future，改为 `Running` |
| `Running` | 某条工作线程 | 改为 `Notified`，暂不入队 | 若没有通知就返回 `Pending`，转为 `Idle` |
| `Notified` | 仍是那条工作线程 | 保持原状态 | 返回 `Pending` 时先还回 Future，再改为 `Queued` 并入队一次 |
| `Idle` | 表中有值，队列里没有 ID | 改为 `Queued`，入队并通知线程 | 等待被领取 |
| 任务已移除 | 不再由调度器持有 | 忽略 | 不再轮询 |

`Running` 和 `Notified` 在返回 `Ready` 时都直接完成。`Future` 完成后不能指望再次轮询仍然有效。编号只增不复用，旧句柄不会唤醒碰巧重用了同一编号的新任务。

关键的先后由同一把调度锁决定。一次唤醒与一次 `Pending` 的写回无论谁先得到锁，都有对应分支。唤醒先到就留下 `Notified`，写回先到就留下 `Idle` 等待唤醒。两条路径最后各有一次可运行机会。`Option<Job>::take` 又在锁内把表中的指针换成 `None`，保证同一时刻只有一个工作线程拿着它。

[`src/tests.rs`](https://github.com/jichen2002/rust-by-reading/blob/master/projects/21-mini-runtime/src/tests.rs) 用 [`poll_fn`](https://doc.rust-lang.org/std/future/fn.poll_fn.html) 把一个闭包包装成 Future。第一轮轮询发送 `(ThreadId, Waker)` 给测试线程，随后通过另一条通道等待放行。测试在这里故意阻塞工作线程，便于观测 `Running` 状态。测试线程连续唤醒同一任务 32 次，在放行前还验证了另一条线程能完成独立任务。放行后这个 Future 总共只被轮询两次。另一项测试用单线程先执行一个后续任务，证明第一次 `Pending` 已经写回，才从外部唤醒原任务。这两个测试分别覆盖提前和延后到达的通知。

**回看**　[17 · 统计等待次数为什么可以用 `Relaxed`][p17-ordering] · [20 · 从就绪事件找到要唤醒的任务][p20-waker]

<a id="steal"></a>

### 4. 谁来执行这次机会？

`State::queues` 是 `Vec<VecDeque<usize>>`，每个工作线程对应一个双端队列。新任务统一交给 0 号队列。`next_id` 优先取自己的队首，空了才依次检查其他线程的队尾。从其他队列拿走工作就是工作窃取。举例来说，0 号队列有任务 1 和 2，1 号队列只有任务 3。1 号先取 3，下一次本地为空，就可以从 0 号尾部取走 2。

领取时 `home` 更新为当前线程编号。若任务再次就绪，会回到刚才执行它的线程对应的队列。这里的“本地”指优先服务和回放的位置，队列本身仍可从其他线程访问。窃取改变了任务归属，无法保证它每次都由同一条线程处理。

所有队列和任务表都在同一把 `Mutex` 下，因此领取、改变任务状态和入队操作互斥。检查所有队列都为空时，`Condvar::wait` 释放这把锁并进入等待，返回后重新检查。可回看 [17 的条件变量等待循环][p17-wait]，这里唤醒并不保证刚入队的任务还没被其他线程取走。最坏情况下要检查一圈队列。这样的锁便于说明正确性，线程数增加后也会带来争用。

真正的 `poll` 发生在锁外。若持有调度锁调用 `poll`，`YieldOnce` 同步唤醒自己时会再次请求同一把锁，执行就无法正常向前推进。锁外调用也使不同任务可以并行计算。当前任务只有在 `poll` 主动返回后才能交出线程，工作窃取拿不到别的线程正在执行的那一次 `poll`。

**接着读**　[23 · 每次轮询结束时恢复原有上下文][p23-instrument] · [23 · 下一轮换线程，怎样检查上下文][p23-migration]

<a id="shutdown"></a><a id="p21-shutdown"></a>

### 5. 结果、关闭和异常

`main` 的 `replies` 类型为 `Vec<(String, std::sync::mpsc::Receiver<u128>)>`。每登记一批，工作线程就有机会开始计算。即使后续输入出错也不能假设前一批没有执行。此时仍能保证不输出半份报告，因为程序只在全部输入合法后才进入写出循环。按输入顺序调用 `recv` 可以得到稳定的输出顺序，这个阻塞发生在主线程。工作线程中的 `poll` 应尽快返回，等待外部 IO 时应登记唤醒句柄并交出执行机会。此例没有提供 IO 驱动，`YieldOnce` 的自唤醒只用于观察调度。

- **正常完成。** 外层异步块先发送结果，再返回 `Ready(())`。执行器移除任务表项。即使主线程提前放弃接收，结果发送失败也只会丢弃该值。
- **轮询 panic。** 在使用栈展开的构建中，`catch_unwind` 捕获本次轮询的异常。`AssertUnwindSafe` 表达本实现的选择，出错的 Future 直接丢弃，绝不会从中间状态继续执行。例如用户 Future 在 `future.await` 中 panic，外层异步块没能发送结果。这里要分开看两个信号。发送端被释放、通道内没有结果时，`recv` 报告断开。工作线程则在捕获 panic 后重新加锁，在正常运行时移除任务表项，在关闭时由关闭流程清空任务表。接收端仅凭断开错误无法判断表项何时被移除。panic 钩子仍可能输出诊断。这里不保证处理析构函数再次 panic、进程中止或永不返回的代码。
- **执行器关闭。** `Drop` 先持锁写入 `closing`，用 `std::mem::take` 把任务表替换为空表，再释放锁并通知所有线程。已经排队或挂起的 Future 在锁外析构，避免其析构逻辑再次唤醒任务时卡住。已经领取的任务允许执行完本轮，可能仍送出结果。线程发现关闭标志后不再领取下一项，所有者通过 `join` 等它们退出。

如果一个 Future 保存了自己的 `Waker`，调度器拥有 Future，Future 又通过唤醒句柄指回调度器。`Ticket` 只持有弱引用，避免形成强引用环。关闭过程中若调度器还在，任务表已经清空，遗留通知找不到对应任务。最后一个强引用释放后，`upgrade` 直接返回 `None`。

**回看**　[08 · 停止接收请求后怎样排空队列][p08-shutdown]

<a id="owner"></a>

`Runtime` 上的 `PhantomData<Rc<()>>` 让所有者类型不能跨线程移动或共享，避免将执行器本身移到它创建的任务中，再尝试等待当前线程退出。真正供各工作线程共享的是 `Arc<Shared>`。这样的 API 只允许所有者提交任务，任务内部不能随意再创建同一执行器的子任务。

**回看**　[15 · `PhantomData<T>` 传达什么所有权信息][p15-marker]

### 核对依据

[Future::poll](https://doc.rust-lang.org/std/future/trait.Future.html#tymethod.poll) · [Pin](https://doc.rust-lang.org/std/pin/struct.Pin.html) · [Wake](https://doc.rust-lang.org/std/task/trait.Wake.html) · [Waker 的合并语义](https://doc.rust-lang.org/std/task/struct.Waker.html#method.wake) · [Weak](https://doc.rust-lang.org/std/sync/struct.Weak.html) · [catch_unwind](https://doc.rust-lang.org/std/panic/fn.catch_unwind.html)

[lookup]: ../../READING.md#lookup
[p05-collect]: ../05-slowlog/GUIDE.md#collect
[p06-job]: ../06-pargrep/GUIDE.md#job
[p08-shutdown]: ../08-kvserve/GUIDE.md#shutdown
[p15-marker]: ../15-mini-vec/GUIDE.md#marker
[p17-ordering]: ../17-bounded-queue/GUIDE.md#ordering
[p17-wait]: ../17-bounded-queue/GUIDE.md#wait
[p19-local]: ../19-mini-executor/GUIDE.md#local
[p19-wake]: ../19-mini-executor/GUIDE.md#wake
[p20-budget]: ../20-mini-reactor/GUIDE.md#budget
[p20-waker]: ../20-mini-reactor/GUIDE.md#waker
[p23-instrument]: ../23-mini-tracing/GUIDE.md#instrument
[p23-migration]: ../23-mini-tracing/GUIDE.md#migration
[r-poll]: ../../READING.md#r-poll
[r-tasks]: ../../READING.md#r-tasks
[r-threads]: ../../READING.md#r-threads
[r-trace]: ../../READING.md#r-trace
