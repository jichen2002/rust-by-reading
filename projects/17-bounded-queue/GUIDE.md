## 一个空位如何让生产者继续？

**相关路线**　[生命周期][r-lifetime] · [线程与关闭][r-threads] · [符号与库速查][lookup]

从仓库根目录运行 `cargo run -q -p bounded-queue -- 1 < projects/17-bounded-queue/fixtures/latency.txt`。主线程先读 `api 24`，再读 `db 80`。容量为 1，第二次 `push` 有可能必须等待。追踪这条路径就能看清锁、条件变量和原子计数各自保护什么。

<a id="wait"></a>

### 1. 队列长度与关闭状态必须一起检查

`BoundedQueue<T>` 中，`capacity` 创建后不再改变。需要多条线程共同读写的是 `State<T>`，里面有 `VecDeque<T>` 和 `closed: bool`。它们一起放进 `Mutex`，在一次加锁期间就能回答“还允许写入吗”和“有空位吗”。

`push(&self, value: T)` 可以通过共享引用修改队列，因为 `Mutex` 提供内部可变性。`lock()` 成功后得到 `MutexGuard<'_, State<T>>`，通过它可以独占访问状态。`push_back` 把新值放在队尾，`pop_front` 取走队首，两个操作都在锁内完成。

| 一种可能的先后 | 生产者 | 消费者 | 队列 |
|---|---|---|---|
| 第一次入队 | 放入 `api 24`，释放锁，通知非空 | 还未拿到锁 | 满 |
| 第二次入队 | 发现满，带着守卫进入 `not_full.wait` | 可以取得锁 | 满 |
| 第一次出队 | 等空位，仍拥有尚未提交的 `db 80` | 取走 `api 24`，释放锁，通知有空位 | 空 |
| 再次检查 | 重新拿到锁，确认未关闭且有空位，放入 `db 80` | 更新自己的汇总表 | 满 |

`Condvar::wait` 接收锁守卫的所有权，把释放互斥锁与进入等待衔接为原子操作，返回前重新拿到同一把锁。若自行先解锁再睡眠，恰好发生在两步之间的通知就可能被错过。等待方法的 `'a` 将归还的守卫与传入守卫的借用关联，`state = self.wait(…, state)` 左侧接回新的守卫，旧的已经移进方法。

为什么两个等待点都是 `while`？条件变量允许虚假唤醒，多生产者时还可能有另一条线程先拿到空位。被唤醒的线程必须重查条件。条件变量只负责提醒等待者，当前能否行动始终由锁内状态决定。

| 操作 | 继续等待的条件 | 结束等待后如何处理 |
|---|---|---|
| `push` | 未关闭且已满 | 已关闭就交还原值，否则入队 |
| `pop` | 未关闭且为空 | 有值就移走队首，空且关闭时返回 `None` |

两个条件变量分别服务于等空位的生产者和等数据的消费者。入队只需提醒一位消费者，出队只需提醒一位生产者。通知到达前若已经有其他线程观察到新状态，醒来的线程也会重新判断。这里没有保证谁先被唤醒。

**回看**　[06 · 等待接收时谁还持有锁][p06-queue]

**接着读**　[19 · 第一次轮询怎样安排下一次执行][p19-yield-once] · [21 · 空闲线程从哪里取下一份工作][p21-steal]

<a id="guard-lifetime"></a>

#### 等待结束后，守卫借用的是哪把锁？

[`BoundedQueue::wait`](https://github.com/jichen2002/rust-by-reading/blob/master/projects/17-bounded-queue/src/lib.rs) 的三个输入都牵涉借用。`&self` 用来访问计数器，`condition: &Condvar` 指定等哪个通知，按值移入的 `MutexGuard<'a, State<T>>` 内部还借着互斥锁。返回的守卫必须沿用第三份借用。

下面把队列状态缩成一个布尔值，保留同样的等待签名。主线程先加锁，再启动借用局部变量的作用域线程。工作线程要取得同一把锁才能把标记设为 `true`。主线程进入 `wait` 释放锁，返回时重新取得锁，再用 `while` 确认标记。

```rust
use std::sync::{Condvar, Mutex, MutexGuard};

struct Gate;
impl Gate {
    fn wait<'a>(&self, cv: &Condvar, guard: MutexGuard<'a, bool>) -> MutexGuard<'a, bool> {
        cv.wait(guard).unwrap()
    }
}

let ready = Mutex::new(false);
let cv = Condvar::new();
std::thread::scope(|scope| {
    let mut guard = ready.lock().unwrap();
    scope.spawn(|| {
        *ready.lock().unwrap() = true;
        cv.notify_one();
    });
    while !*guard {
        guard = Gate.wait(&cv, guard);
    }
    assert!(*guard);
});
```

这里的 `struct Gate;` 声明了一个没有字段的结构体。表达式中的 `Gate` 就是一个值，`Gate.wait(…)` 会为 `&self` 自动借用这个值。`*ready.lock().unwrap() = true` 则通过守卫修改受保护的布尔值。临时守卫在分号处释放，下一行才发出通知。`scope.spawn` 允许工作线程借用外层的 `ready` 和 `cv`，因为 `std::thread::scope` 返回前会等待这些线程结束。

只改方法签名，去掉 `<'a>` 声明，把守卫里的两处 `'a` 都写成 `'_`。即使没有调用点，编译器检查方法体时就会拒绝返回守卫。

```compile_fail
use std::sync::{Condvar, MutexGuard};

struct Gate;
impl Gate {
    fn wait(&self, cv: &Condvar, guard: MutexGuard<'_, bool>) -> MutexGuard<'_, bool> {
        cv.wait(guard).unwrap()
    }
}
```

根据[方法的生命周期省略规则](https://doc.rust-lang.org/reference/lifetime-elision.html)，输出的 `'_` 会跟随 `&self`。可 `cv.wait(guard).unwrap()` 交回的守卫仍然借用原来的锁，调用者完全可以传入一个比 `&self` 借用期更短的守卫。编译器因此在这条尾表达式上报告 `lifetime may not live long enough`。显式命名 `'a` 把输入、输出两个守卫关联起来，同时允许接收者和条件变量各有自己的借用期。

**回看**　[16 · 对象被取走后，池为什么还要活着][p16-lifetime]

<a id="close"></a>

### 2. 为什么不能在生产结束时立即使用 `?`？

`main.rs` 先用 `thread::scope` 启动消费者，再在当前线程调用 `produce`。`produce` 的返回值先放在局部变量 `result` 中。即使第 2 行解析失败，下一行代码仍然会运行 `queue.close()`。消费者收到关闭信号后处理完已经入队的 `api 24`，下次 `pop` 返回 `None`，于是它交回汇总表。主线程在 `join` 后才执行 `result?`。若读取失败，这张部分结果表直接释放。

这里有两个返回位置。`|scope| -> io::Result<_>` 里的 `_` 从 `Ok(peaks)` 推断为 `BTreeMap<String, u64>`。闭包内的 `result?` 出错时先退出闭包，`thread::scope(…)?` 末尾的问号才把同一个错误继续传出 `main`。`worker.join()` 则检查线程是否正常返回，线程发生 panic 和输入行解析失败走的是两条路径。

如果把 `?` 提到 `produce` 调用处，失败会提前离开作用域闭包。`thread::scope` 必须等内部线程退出，消费者却在等待生产者永远不会再送来的下一项，双方都不能完成。完整的错误路径要包含关闭和等待。

`close` 在队列锁下把 `closed` 写成 `true`，随后分别对两个条件变量调用 `notify_all`。生产者和消费者都可能在等待，每个等待者都需要重新检查终止条件。重复关闭不会重开队列。关闭和入队谁先在锁内完成，决定了这一次写入的归属。

- 先入队，`push` 返回 `Ok(())`，即使之后关闭，值仍可取走。
- 先关闭，`push` 返回 `Err(value)`，包括先前因队满而等待的生产者。调用者可以保存这条记录或交给其他队列。
- 关闭且排空后，每次 `pop` 都返回 `None`，区别于暂时空的开放队列。

多个生产者共用队列时，通常由协调方等所有生产者都结束后再关闭。测试用内层 `thread::scope` 等写入者结束，外层的两个消费者同时持续排空队列，避免队满时无人取走数据。

**回看**　[06 · 先断开发送端，再逐个等待线程][p06-shutdown] · [08 · 停止接收请求后怎样排空队列][p08-shutdown]

<a id="send"></a>

### 3. 共享队列，转移样本

`Sample` 是 `(String, u64)` 的类型别名。服务名从当前行借出来，只在解析时有效，`name.to_owned()` 将它变成独立的 `String`。之后从生产者到队列、再到消费者都按值移动。`BTreeMap::entry(name).or_insert(ms)` 根据服务名找到或建立一个位置，返回 `&mut u64`。`*peak = (*peak).max(ms)` 读出旧峰值，再通过同一可变引用写回较大的值。汇总表只归消费者持有，不必额外加锁。

`Send` 表示值可以安全地跨线程转交。`Sync` 表示共享引用可以安全地跨线程传递，即 `&T: Send`。本例通过 `thread::scope` 共享对栈上队列的借用，作用域保证线程结束前队列仍然有效。若要让线程独立于这个作用域存活，可以回看 [06 用 `Arc` 共同拥有队列的方式][p06-queue]。

当 `T: Send` 时，`VecDeque<T>` 和包含它的 `State<T>` 可以跨线程转交。标准库让 `Mutex<State<T>>` 在这个条件下具备 `Sync`，因为每个持锁者独占内部值。`BoundedQueue<T>` 的其余字段也都支持线程共享。编译器据此自动推导，无须手写 `unsafe impl`。下面用能移动但不能直接共享的 `Cell` 检查这个区别。

```rust
use std::cell::Cell;
use std::sync::Mutex;

fn can_share<T: Sync>() {}
fn can_send<T: Send>() {}

can_send::<Cell<u64>>();
can_share::<Mutex<Cell<u64>>>();
```

```compile_fail,E0277
use std::cell::Cell;
fn can_share<T: Sync>() {}
can_share::<Cell<u64>>();
```

**回看**　[15 · `PhantomData<T>` 传达什么所有权信息][p15-marker]

<a id="ordering"></a>

### 4. 哪一次读取可以用 Relaxed？

`waiting` 记录已进入 `wait`、尚未执行减计数的调用数。线程持有队列锁时先做 `fetch_add(1, Ordering::Relaxed)`，条件变量归还锁后再做 `fetch_sub`。这个区间包含即将睡眠和已经被唤醒但尚未恢复执行的时刻。`waiting()` 可以在不争用队列锁的情况下采集这个观察值。

`Relaxed` 保证这些读改写在该原子变量上不可分割，多次增量不会互相覆盖。它不负责让观察者看到另一个线程写入的样本内容。哪怕读到 `waiting() == 0` 也不能推出队列有空位、数据可读或者已经关闭。即便把计数改为 `SeqCst`，单个计数也无法表达这些事实。

当一个线程要通过一个标志公布另一处已经写好的数据时，常见做法是在写标志时使用 `Release`，另一个线程用 `Acquire` 读到对应发布的值后再使用数据。此处真正的数据可见性由同一把互斥锁的释放与后续获取建立。队列的正确性不依赖观察计数。

单元测试用计数把关闭安排到写入者已经等空位之后。即使测试正好看到计数增加、写入者还没进入 `Condvar::wait`，测试的 `close` 也必须先拿到同一把锁，因此无法在检查条件与正式等待之间抢先完成关闭。

**对照阅读**　[15 · 用计数器核对每个元素的析构次数][p15-drop-count] · [21 · 唤醒早于 `Pending` 时怎样记录][p21-states]

<a id="consumers"></a>

#### 两个消费者怎样证明没有漏取和重复取？

`concurrent_consumers_receive_each_item_exactly_once` 里的 `std::iter::from_fn(|| queue.pop())` 每次被索取时调用一次 `pop`。开放队列暂时为空会阻塞，只有关闭且排空才会得到 `None`，因此 `collect::<Vec<_>>()` 可以把每条线程实际拿到的值全部保留。可对照 [11 的 next 与结束条件][p11-next]。

测试把 `0..100` 和 `100..200` 交给不同生产者。两条消费者线程的结果可能长短悬殊，也可能交错出现。主线程用 `extend` 合并两个向量，`sort_unstable` 原地排序后逐项比较 `0..200`。只检查长度会漏掉“少了 42、却多取一次 43”这样的错误。排序后的比较能发现它，但不能据此推断不同线程获得锁的顺序。

### 核对依据

[Condvar::wait](https://doc.rust-lang.org/std/sync/struct.Condvar.html#method.wait) · [Mutex](https://doc.rust-lang.org/std/sync/struct.Mutex.html) · [Sync](https://doc.rust-lang.org/std/marker/trait.Sync.html) · [作用域线程](https://doc.rust-lang.org/std/thread/fn.scope.html) · [原子内存序](https://doc.rust-lang.org/std/sync/atomic/enum.Ordering.html)

[lookup]: ../../READING.md#lookup
[p06-queue]: ../06-pargrep/GUIDE.md#queue
[p06-shutdown]: ../06-pargrep/GUIDE.md#shutdown
[p08-shutdown]: ../08-kvserve/GUIDE.md#shutdown
[p11-next]: ../11-iterkit/GUIDE.md#next
[p15-drop-count]: ../15-mini-vec/GUIDE.md#drop-count
[p15-marker]: ../15-mini-vec/GUIDE.md#marker
[p16-lifetime]: ../16-object-pool/GUIDE.md#lifetime
[p19-yield-once]: ../19-mini-executor/GUIDE.md#yield-once
[p21-states]: ../21-mini-runtime/GUIDE.md#states
[p21-steal]: ../21-mini-runtime/GUIDE.md#steal
[r-lifetime]: ../../READING.md#r-lifetime
[r-threads]: ../../READING.md#r-threads
