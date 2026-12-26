## 一件苹果的报价经过了哪些类型？

**相关路线**　[泛型与关联类型][r-types] · [静态与动态分发][r-dispatch] · [守卫与析构][r-guards] · [并发限制][r-limits] · [取消与回执][r-cancel] · [符号与库速查][lookup]

先看 [catalog.rs](https://github.com/jichen2002/rust-by-reading/blob/master/projects/22-mini-service/src/catalog.rs) 中的 `Catalog::call`。它按请求延时，查苹果和梨的价格，再返回件数和总价。它没有决定并发上限、请求期限或输出格式。调用方为什么能把一套新的规则包在它外面，最后仍然只调用一次 `service.call(request).await`？

<a id="input"></a><a id="p22-input"></a>

### 从文件中的 `apple 2 20` 到一笔请求

[命令行入口](https://github.com/jichen2002/rust-by-reading/blob/master/projects/22-mini-service/src/main.rs) 和 [07 的入口][p07-cli] 都用 `#[tokio::main(flavor = "current_thread")]`。运行时在当前线程推进任务。`fs::read_to_string` 和 `Write::write_all` 都是同步操作，分别在提交第一笔报价之前和成功回收全部报价之后执行。

`Request::parse` 先借用输入行的三个词，构造请求时再决定哪些值要自己持有。

| 原词 | 转换 | 依据 |
|---|---|---|
| `"apple"` | `product.into()` 产生独立的 `String` | 目标字段的类型决定转换方向，任务无需借用整份文件 |
| `"2"` | `count.parse()` 解析成 `NonZeroU16` | 结构体的 `count` 字段约束了成功类型。零在解析阶段就被拒绝，报价时 `get()` 取回 `u16` |
| `"20"` | 先解析为 `u32`，再由 `delay.into()` 扩为 `u64` | `Duration::from_millis` 要求毫秒数为 `u64`。此处扩宽无需处理失败 |

<a id="nonzero"></a>

对照组装服务的 `2.try_into().unwrap()`。`Limit::new` 要求 `NonZeroUsize`，没有后缀的 `2` 在这里推断为 `usize`。从 `usize` 转成 `NonZeroUsize` 要检查零值，故 `try_into` 返回 `Result`。这里可以直接 `unwrap`，因为常量 2 非零。下面把两种转换分开看，分别用 2 和 0 比较结果。

```rust
use std::num::NonZeroUsize;

let delay: u64 = 2_u32.into();
let permits: NonZeroUsize = 2.try_into().unwrap();
assert_eq!(delay, 2);
assert_eq!(permits.get(), 2);

let delay: u64 = 0_u32.into();
let permits: Result<NonZeroUsize, _> = 0.try_into();
assert_eq!(delay, 0);
assert!(permits.is_err());
```

如果输入已经有明确类型 `u16`，把 `2` 改成 `2_u16` 会怎样？编译器要找到这对源类型和目标类型之间的转换实现，不能把几次可行的转换自动串起来。

```compile_fail,E0277
use std::num::NonZeroUsize;
let permits: NonZeroUsize = 2_u16.try_into().unwrap(); // E0277，缺少从 u16 直接转换的实现
```

显式用 `usize::from` 做一次无损转换，接下来才是非零检查。

```rust
use std::num::NonZeroUsize;
let n = 2_u16;
let permits: NonZeroUsize = usize::from(n).try_into().unwrap();
assert_eq!(permits.get(), 2);
```

**回看**　[09 · 用 `ok` 把不同失败合成缺失][p09-capacity]

<a id="service"></a>

### 1　异步 trait 的调用者需要哪些保证？

[service.rs](https://github.com/jichen2002/rust-by-reading/blob/master/projects/22-mini-service/src/service.rs) 定义了本项目的服务接口。先把格式压到几行，观察返回位置的约束。

```text
trait Service<Request>: Sync {
    type Response;
    type Error;
    fn call(&self, request: Request)
        -> impl Future<Output = Result<Self::Response, Self::Error>> + Send;
}
```

`Request` 是 trait 的类型参数。一个服务理论上可以为不同请求类型分别实现这个 trait。选定一组实现后，关联类型 `Response` 和 `Error` 就确定了。对 `impl Service<Request> for Catalog`，这两个名字分别指向 `Quote` 和 `Missing`。

`call` 直接返回一个实现了 `Future` 的值。把 `Catalog` 代入，等待它完成才得到 `Result<Quote, Missing>`。实现里写 `async fn call(&self, request: Request) -> Result<Quote, Missing>` 就能满足这个签名，编译器还会检查该异步函数生成的 Future 是否为 `Send`。

为什么不在 trait 里也直接写 `async fn`？下面的原生异步方法本身合法。问题出在调用者试图仅凭 `S: Local` 就证明返回的 Future 可以跨线程移动。

```compile_fail,E0277
trait Local {
    async fn call(&self) -> u32;
}

fn require_send<T: Send>(_: T) {}

fn submit<S: Local>(service: &S) {
    require_send(service.call());
}
```

`async fn` 声明给出了等待后的结果类型，没有给所有实现的 Future 加上 `Send`。即使把 `Local` 本身限制为 `Sync`，某个实现仍可能在方法内部把不能跨线程移动的局部变量保留到暂停点之后。这里通过 `fn ... -> impl Future<...> + Send` 把要求直接写进调用契约。

实际程序的 `JoinSet::spawn` 要求提交的异步块满足 `Send + 'static`。哪怕选择单线程 Tokio 运行时，方法签名也没有改变。三处容易读混的约束分别作用在不同对象上。

| 约束 | 为什么需要 |
|---|---|
| `Service<Request>: Sync` | `call` 借用 `&self`。共享引用 `&S` 要能跨线程移动，需要 `S: Sync` |
| `R: Send` | 中间件生成的 Future 会拥有请求，例如持有它等待许可 |
| `impl Future<...> + Send` | 内层请求的 Future 在等待时保存在外层任务里，外层也要能够移动 |

这里没有要求每次 `call` 的 Future 都是 `'static`。任务自己拥有 `Arc`，在任务内部借它创建 Future，再等到借用结束。和 [07 中提交独立任务][p07-tasks] 一样，外层任务拥有所需数据，内层调用可以短暂借用。

<a id="layers"></a><a id="p22-layers"></a>

### 2　把三层泛型从里向外代入

`quotes()` 返回 `impl Service<Request, Response = String, Error = Timed<Missing>>`。尖括号里第一个位置选择请求类型，两个等号固定关联类型。编译器知道它的具体结构，调用者只需使用声明承诺的接口。这种静态分发不需要把每次调用装箱，也不能把两个不同的具体服务随意放在同一个返回 `impl Service` 的函数的不同分支里。

| 组合到这里 | 成功类型 | 错误类型 | 新增行为 |
|---|---|---|---|
| `Catalog` | `Quote` | `Missing` | 等待并计算金额 |
| `Deadline<Catalog>` | `Quote` | `Timed<Missing>` | 为超时增加独立错误分支 |
| `Limit<Deadline<Catalog>>` | `Quote` | `Timed<Missing>` | 共享许可，限制同时执行的报价数 |
| `MapResponse<Limit<Deadline<Catalog>>, F>` | `String` | `Timed<Missing>` | 仅转换成功结果 |

读 `impl<R, S, F, Out> Service<R> for MapResponse<S, F>` 时，先看最右边。这个结构体只保存内层服务 `S` 和转换器 `F`。`R` 由调用方发来的请求确定，`Out` 由 `F: Fn(S::Response) -> Out + Sync` 确定。`Sync` 约束的是转换器 `F`。多个请求都要共享它，所以选择能够通过共享借用反复调用的 `Fn`。

`self.inner.call(request).await.map(&self.map)` 的接收者是 `Result`。若结果是 `Ok(quote)`，`map` 立刻通过借来的转换器把它变成 `Ok(String)`。若结果是 `Err(error)`，原错误直接透传。这里不需要额外的异步任务，也没有迭代器式的延迟消费。

再拆开 `Deadline` 内的等待结果。`tokio::time::timeout` 自己可能失败，内部服务也可能失败，两者组成 `Result<Result<Quote, Missing>, Elapsed>`。

| 等待结果 | 展平后 |
|---|---|
| `Ok(Ok(quote))` | `Ok(quote)` |
| `Ok(Err(Missing))` | `Err(Timed::Inner(Missing))` |
| `Err(elapsed)` | `Err(Timed::Timeout)` |

`reply.map_err(Timed::Inner)` 把枚举变体构造函数用作错误转换器。它只改内层失败，不触碰报价。计时器错误则由外层 `match` 处理，本项目只保留超时分类。

**对照阅读**　[05 · 先看接收者再判断 `map` 何时执行][p05-fold] · [23 · 用 `??` 逐层取出任务和业务结果][p23-nested-result]

<a id="order"></a><a id="p22-order"></a>

### 3　排队的七十毫秒算不算超时？

看测试 `layer_order_decides_whether_waiting_counts`。两个请求同时到达，各需要约 70 毫秒，只有一张许可，每笔预算 100 毫秒。用 `#[tokio::test(start_paused = true)]` 暂停 Tokio 时间后，运行时在没有其他可执行工作时可以自动前进到计时器就绪的时刻。

| 近似时刻 | `Limit<Deadline<Delay>>` | `Deadline<Limit<Delay>>` |
|---|---|---|
| 0 ms | 获准者开始计时，另一笔只等许可 | 两笔同时开始计时，其中一笔等许可 |
| 70 ms | 首笔完成，第二笔刚开始使用自己的预算 | 首笔完成，第二笔只剩约 30 毫秒 |
| 100 ms | 第二笔还可以继续 | 第二笔超时 |
| 140 ms | 两笔均已成功 | 第二笔的等待已经结束 |

`slots` 是 Tokio 的计数信号量 `tokio::sync::Semaphore`。每次 `acquire` 成功就借出一张许可，许可用完时，下一位申请者要等待有人归还。

`Limit::call` 中的 `let _permit = self.slots.acquire().await...;` 把许可绑定到局部变量。下划线前缀表示不在后文显式读取这个名字，许可仍然存在。换成 `let _ = ...;` 就没有绑定，语句一结束许可就被释放，限制会失效。

正常返回、业务出错或外层超时丢弃等待中的 Future 时，许可守卫都会随作用域结束而归还。这与 [16 中的对象池守卫][p16-drop] 相同。计时器不能抢占一段长期不让出执行权的同步计算，也不能撤销一个外部系统已完成的操作。本例只等待计时器和查价，无需回滚业务状态。

**对照阅读**　[12 · 中间件顺序怎样决定 404 是否扣额度][p12-layers] · [23 · 每次轮询结束时恢复原有上下文][p23-instrument]

<a id="gat"></a>

### 4　若响应要借用价目表，普通关联类型还够用吗？

`Catalog` 返回的 `Quote` 只有两个整数。一次实现指定 `type Response = Quote`，每次请求都能返回这种独立值。若把需求换成“借出价目表里的商品名”，结果的有效期就要依赖**本次**对价目表的借用。

下面是一个独立的小例子，先把异步调度拿掉，只关注返回的类型。`type Reply<'a>` 是泛型关联类型，通常简称 GAT。

```rust
trait Names {
    type Reply<'a> where Self: 'a;

    fn first<'a>(&'a self) -> Option<Self::Reply<'a>>;
}

struct Catalog(Vec<String>);

impl Names for Catalog {
    type Reply<'a> = &'a str where Self: 'a;

    fn first<'a>(&'a self) -> Option<Self::Reply<'a>> {
        self.0.first().map(String::as_str)
    }
}

let mut catalog = Catalog(vec!["apple".to_owned()]);
let first = catalog.first().unwrap();
assert_eq!(first, "apple");
catalog.0.clear();
assert_eq!(catalog.first(), None);
```

`Reply` 现在需要传入生命周期才能成为一个具体类型。`first<'a>(&'a self)` 根据这一次借用选出 `Self::Reply<'a>`，在该实现里就是 `&'a str`。`where Self: 'a` 要求实现者的类型在这段借用中有效。它不会延长价目表的寿命，也没有要求价目表存活到进程退出。

原程序的任务需要把结果带回 `JoinSet`。用拥有数据的 `String` 可以独立于价目表存活，避免把任务内部的局部借用送到外部。是否需要 GAT，取决于结果类型是否需要随借用改变。

**回看**　[12 · 一份回调接受每一轮不同的借用][p12-hrtb]

<a id="dyn"></a>

### 5　如果运行时才能决定走哪条报价路径呢？

现在同一件商品有两种展示方式。常规服务要显示件数和金额，简版服务只需要金额，而且少一层并发限制。打开 [catalog.rs 的对照测试](https://github.com/jichen2002/rust-by-reading/blob/master/projects/22-mini-service/src/catalog.rs)，沿着 `two_service_types_can_share_one_list` 读。对同一行 `apple 2 20`，它们分别返回 `OK 2 件 600 分` 和 `600 分`。

这两个值拥有不同的中间件类型。能否沿用 [12 的动态分发][p12-dispatch]，把它们装进同一个列表？即使指定完所有关联类型，原接口的 `call` 仍返回 `impl Future`。不同实现可以生成不同形状的状态机。这个方法不能通过 `dyn Service` 调用，编译器会拒绝下面的简化写法。

```compile_fail,E0038
trait Service {
    fn call(&self) -> impl std::future::Future<Output = String> + Send;
}
fn choose(_: &dyn Service) {}
```

测试中增加了一个适配接口 `DynQuotes`。它有两处动态分发，分别解决两个问题。

| 读到这里 | 具体类型藏在哪里 | 何时调用 |
|---|---|---|
| `&dyn DynQuotes` | 借来的服务引用背后，可以是常规服务或简版服务 | `quote(request)` 按当前服务选择实现 |
| `Pin<Box<dyn Future<Output = Result<String, Timed<Missing>>> + Send + 'a>>` | 统一的指针背后，可以是任一实现创建的 Future | `.await` 驱动它时，按当前 Future 选择 `poll` |

测试用 `services.into_iter().zip(…)` 将服务和预期文字一一配对。`reply.ok()` 把 `Result<String, Timed<Missing>>` 简化成 `Option<String>`，再用 `as_deref()` 借出 `Option<&str>`。该断言只关心成功文字是否匹配，错误都会变成 `None`。对超时路径，`matches!(late, Err(Timed::Timeout))` 要求保留完整的错误类型，换成 `late.is_err()` 就无法排除商品缺失。

`type Reply<'a> = …` 给第二行的长类型取了别名。`fn quote(&self, request: Request) -> Reply<'_>` 中，唯一输入引用是 `&self`，所以可以展开成 `fn quote<'a>(&'a self, request: Request) -> Reply<'a>`。这里 `request` 已经按值移入，Future 仍然可以借用服务。若从别名里的 `dyn Future` 去掉 `+ 'a`，并移除别名的生命周期参数，在这个类型定义里对象的生命周期约束会默认成 `'static`，便无法普遍容纳借用局部服务的 Future。

`impl<S> DynQuotes for S where S: Service<…>` 一次适配所有满足约束的服务。`Box::pin` 把本次调用的状态机放进堆分配并固定它的位置，随后返回值被转换为统一的指针类型。列表只借用已有服务。每次调用要承担装箱和间接调用的代价，因此命令行主路径在组合已知时保留了泛型写法。

<a id="tasks"></a><a id="p22-tasks"></a>

### 6　最后看任务在哪里创建和回收

`quote_batch` 先调用 `collect::<Result<_, _>>()?`。外层 `Result` 收集每行的验证结果，遇到首个错误停止。成功时由左边的 `Vec<_>` 推断出 `Vec<Request>`，然后才会提交任务。`Request` 拥有商品名，方便进入 `async move`。

每个任务通过 `Arc::clone` 指向同一份已组装服务。若在循环里为每笔请求调用 `quotes()`，每个任务都会拥有独立信号量，无法限制整批处理的并发数。这里限制内层调用数，仍会为每行创建一个任务，和 [07 在提交前检查集合长度的方案][p07-limit] 有不同的内存代价。

留意测试与主程序的区别。`tokio::join!(inside.call(70), inside.call(70))` 在当前任务里并发轮询两个分支，两个分支都完成后，按参数顺序返回一对结果。这里没有创建两个独立任务。`quote_batch` 则用 `JoinSet::spawn` 分别提交任务，先完成的可以先被取走。

结合 [23 · `try_join!` 提前返回的例子][p23-join]，再看两个分支如果持有的是已提交任务的句柄，等待到一半退出会发生什么。

<a id="join-error"></a>

#### TIMEOUT 和取消任务，外层拿到的值一样吗？

在 `quote_batch` 中，[`tasks.join_next().await`](https://docs.rs/tokio/latest/tokio/task/struct.JoinSet.html#method.join_next) 的类型是 `Option<Result<(usize, String), tokio::task::JoinError>>`。从外往里读，先判断集合里是否还有任务可回收，再判断这个任务是否交出了约定的二元组。

| 观察到的值 | 发生了什么 | `quote_batch` 怎么处理 |
|---|---|---|
| `Some(Ok((index, row)))` | 任务正常返回。哪怕查不到商品或内层调用超时，任务也已经把结果写成了 `MISSING` 或 `TIMEOUT` 一行 | 用输入下标填回 `rows[index]`，继续回收 |
| `Some(Err(error))` | 任务被取消，或任务发生了被 Tokio 捕获的 panic。此时拿不到二元组 | `map_err` 将错误转成字符串，`?` 让整批提前返回 `Err` |
| `None` | 集合为空。还有未完成的任务时，`join_next` 会等待 | 结束循环，用 `rows.concat()` 按输入顺序合并各行 |

当前报价流程没有主动取消任务的分支。超时丢弃的是内层调用的 Future，外层任务还要把结果格式化。对照 [07 的取消语义][p07-cancel] 和 [`catalog.rs` 的两个测试](https://github.com/jichen2002/rust-by-reading/blob/master/projects/22-mini-service/src/catalog.rs) 可以分别看到两层结果。

- `reports_success_missing_and_timeout_in_input_order` 走真实报价路径，确认包含 `TIMEOUT` 的整批仍能成功。
- `join_errors_distinguish_cancellation_and_panic` 单独控制任务集合。先取消一个不会自行结束的任务，再让另一个任务 panic，分别用 [`JoinError`](https://docs.rs/tokio/latest/tokio/task/struct.JoinError.html) 的 `is_cancelled()` 和 `is_panic()` 验证原因。

**对照阅读**　[08 · 客户端放弃等待后写入还会继续吗][p08-cancel] · [23 · 丢弃任务句柄后任务还会运行吗][p23-join]

### 核对依据

[trait 中的异步方法与 Send](https://blog.rust-lang.org/2023/12/21/async-fn-rpit-in-traits/) · [关联类型与 GAT](https://doc.rust-lang.org/reference/items/associated-items.html#associated-types) · [Sync](https://doc.rust-lang.org/std/marker/trait.Sync.html) · [Semaphore::acquire](https://docs.rs/tokio/latest/tokio/sync/struct.Semaphore.html#method.acquire) · [timeout](https://docs.rs/tokio/latest/tokio/time/fn.timeout.html) · [Tokio 测试时间](https://docs.rs/tokio/latest/tokio/time/fn.pause.html) · [trait 的动态分发条件](https://doc.rust-lang.org/reference/items/traits.html#dyn-compatibility) · [trait 对象的默认生命周期](https://doc.rust-lang.org/reference/lifetime-elision.html#default-trait-object-lifetimes)

[lookup]: ../../READING.md#lookup
[p05-fold]: ../05-slowlog/GUIDE.md#fold
[p07-cancel]: ../07-httpcheck/GUIDE.md#cancel
[p07-cli]: ../07-httpcheck/GUIDE.md#cli
[p07-limit]: ../07-httpcheck/GUIDE.md#limit
[p07-tasks]: ../07-httpcheck/GUIDE.md#tasks
[p08-cancel]: ../08-kvserve/GUIDE.md#cancel
[p09-capacity]: ../09-lru-cache/GUIDE.md#capacity
[p12-dispatch]: ../12-middleware/GUIDE.md#dispatch
[p12-hrtb]: ../12-middleware/GUIDE.md#hrtb
[p12-layers]: ../12-middleware/GUIDE.md#layers
[p16-drop]: ../16-object-pool/GUIDE.md#drop
[p23-instrument]: ../23-mini-tracing/GUIDE.md#instrument
[p23-join]: ../23-mini-tracing/GUIDE.md#join
[p23-nested-result]: ../23-mini-tracing/GUIDE.md#nested-result
[r-cancel]: ../../READING.md#r-cancel
[r-dispatch]: ../../READING.md#r-dispatch
[r-guards]: ../../READING.md#r-guards
[r-limits]: ../../READING.md#r-limits
[r-types]: ../../READING.md#r-types
