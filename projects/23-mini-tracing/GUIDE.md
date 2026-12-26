## 为什么 handle 结束时，路径里没有 measure？

**相关路线**　[守卫与析构][r-guards] · [宏展开][r-macros] · [任务与所有权][r-tasks] · [取消与回执][r-cancel] · [跨任务追踪][r-trace] · [符号与库速查][lookup]

[main.rs](https://github.com/jichen2002/rust-by-reading/blob/master/projects/23-mini-tracing/src/main.rs) 中 `handle` 启动 `measure`，等待子任务结束后再记录 `end`。样本里的第一份报告包含三次观察。

| 读取位置 | 期望看到的路径 | 路径从哪里来 |
|---|---|---|
| `handle` 开始 | `http-1/handle` | 输入编号构造根，进入同名函数 |
| `measure` 经过一次让出后 | `http-1/handle/measure` | 显式传递父路径，再进入同名子函数 |
| `handle` 恢复 | `http-1/handle` | 父任务重新安装自己的上下文 |

下面将追踪中的一个操作范围称为跨度（span）。本例用带层次的路径表示跨度。每次记录都从当前上下文读取，函数之间没有额外的路径形参。

<a id="span"></a>

### 1　线程局部槽位的寿命和任务的寿命

从 [lib.rs](https://github.com/jichen2002/rust-by-reading/blob/master/projects/23-mini-tracing/src/lib.rs) 找到 `thread_local!`。这个标准库宏给每条线程提供独立的 `CURRENT`。同一线程上的多个异步任务仍然看见同一个槽位。如果任务 A 把身份写进去，挂起时一直留着，运行中的任务 B 就可能读到 A 的身份。

<a id="tls"></a>

#### `const { … }` 会让当前路径固定下来吗？

`static CURRENT: RefCell<Option<Span>> = const { RefCell::new(None) };` 写在 `thread_local!` 内。右侧的 [`const` 块](https://doc.rust-lang.org/reference/expressions/block-expr.html#const-blocks) 要求初始表达式能在编译期求值。每条线程的初始状态都是 `None`。程序运行时，`CURRENT.with(…)` 才会把当前线程的槽位借给闭包，闭包仍能通过 `RefCell` 改变其中的值。对照入口的 `const ROOT: &str`，后者直接给固定文本取了名字。

下面把路径简化成整数。父线程把槽位改为 7 后，新线程仍从空值开始，子线程写入的 9 也不会覆盖父线程的值。

```rust
use std::cell::RefCell;
thread_local! {
    static CURRENT: RefCell<Option<u32>> = const { RefCell::new(None) };
}

assert_eq!(CURRENT.with(|slot| slot.replace(Some(7))), None);
std::thread::spawn(|| {
    assert_eq!(CURRENT.with(|slot| slot.replace(Some(9))), None);
    assert_eq!(CURRENT.with(|slot| *slot.borrow()), Some(9));
}).join().unwrap();
assert_eq!(CURRENT.with(|slot| *slot.borrow()), Some(7));
```

`slot.borrow()` 取得共享借用守卫。这里 `*slot.borrow()` 可以复制出整个 `Option<u32>`。实际的 `Span` 没有实现 `Copy`。要把当前值交给调用者，同时保留槽位里的值，本例会克隆 `Option<Span>`。回到 [10 的运行时借用检查][p10-borrow]，只要旧的共享借用仍在，`replace` 所需的独占访问就无法成立。

`RefCell<Option<Span>>` 可以拆成三层。

- `Span(Arc<str>)` 是元组结构体。`Span::clone` 克隆原子引用计数句柄，共享同一份路径文本。创建子路径则要分配新文本。
- `Option<Span>` 区分有当前路径与 `None`。未绑定的独立任务也可以合法运行。
- `RefCell` 允许通过共享引用更新槽位，运行时检查借用冲突。`CURRENT.with(|slot| …)` 借给闭包当前线程的槽位。`slot.borrow().clone()` 克隆内部的 `Option<Span>`，闭包返回时短借用就结束。

`Span::enter` 通过 `slot.replace(Some(self.clone()))` 安装新值并取回旧值，交给 `Restore`。`impl Drop for Restore` 在守卫离开作用域时用旧值替换回去。`drop(&mut self)` 只能可变借用守卫，`self.0.take()` 将旧 `Option` 取走，在原位留下 `None`。对照 [16 · 归还借出的对象][p16-drop]，两处都用 `take` 从可变借用中取走值，这里取回的是进入前的路径。

这段独立的标准库示例可以只读恢复顺序。`_guard` 是有名字的绑定，活到作用域结束。若写成 `let _ = …`，临时守卫会在语句结束时就被丢弃。

```rust
use std::cell::Cell;
struct Restore<'a>(&'a Cell<u8>, u8);
impl Drop for Restore<'_> {
    fn drop(&mut self) { self.0.set(self.1); }
}
let current = Cell::new(1);
{
    let _guard = Restore(&current, current.replace(2));
    assert_eq!(current.get(), 2);
}
assert_eq!(current.get(), 1);
```

<a id="instrument"></a>

### 2　守卫的作用域必须选在哪里

错误示意，以下片段省略类型上下文。

```text
async move {
    let _guard = span.enter();
    work.await
}
```

如果 `work` 暂停，外层异步块的局部变量可能保存在状态机中，`_guard` 也会留到以后。线程已经开始执行别的任务，它却还没恢复旧槽位。解决办法是把生命周期较长的身份交给 Future 持有，把实际进入和恢复限制在一次同步 `poll` 之内。

`Instrument: Future + Sized` 是本项目的扩展 trait。`impl<F: Future> Instrument for F {}` 是一份覆盖所有满足条件的 `F` 的实现。花括号内为空，因为 `instrument` 的方法体已经写在 trait 中。调用处把 trait 引入作用域后，`handle(body).instrument(root)` 消耗原 Future，得到 `Instrumented<F>`。

| `Instrumented::poll` 里的操作 | 这一步掌握的数据 |
|---|---|
| `self.get_mut()` | 外层含 `Pin<Box<F>>` 与 `Span`，两个句柄可移动，因此可以拿到外层的普通可变引用 |
| `let _restore = this.span.enter();` | 旧路径装进本轮局部守卫，线程槽位改成当前任务的路径 |
| `this.inner.as_mut().poll(cx)` | `Pin<&mut F>` 原地轮询内部任务，复用调用者提供的 `Context` 和 Waker |
| 返回 `Poll<F::Output>` | 无论 `Pending` 还是 `Ready(value)`，同步函数退出时都恢复旧值 |

内层 `F` 可能没有实现 `Unpin`，`Box::pin` 保证它不随外层句柄移动。`type Output = F::Output` 让包装前后的异步结果类型一致。包装器保留具体的泛型 `F`，调用内层 `poll` 时无须经由 `dyn Future` 动态分发。每层包装仍会调用一次 `Box::pin`，为本例中占用非零字节的 Future 分配堆空间。

`Pending` 返回时已经恢复槽位，所以此后取消并丢弃 Future 也不会遗留它的上下文。若轮询发生 panic 并展开调用栈，守卫同样会析构。进程直接中止时没有这项保证。这个简化实现只在轮询期间安装跨度，内部 Future 的析构函数没有额外的进入逻辑。

**回看**　[19 · 单线程执行器能借哪些局部数据][p19-local] · [19 · 固定 Future 后怎样逐轮借给 `poll`][p19-pin] · [21 · 空闲线程从哪里取下一份工作][p21-steal] · [22 · 排队算不算超时，许可何时归还][p22-order]

<a id="migration"></a>

#### 如果下一次轮询换了一条线程呢？

看 [lib.rs](https://github.com/jichen2002/rust-by-reading/blob/master/projects/23-mini-tracing/src/lib.rs) 的 `span_follows_the_future_between_threads`。为了让迁移一定发生，测试手动安排两轮 `poll`，第一轮结束后才把同一个任务交给新线程。`poll_fn` 把闭包封装成 Future，闭包捕获的 `first` 记录是否已经让出过一次。

| 线程 | 调用前的槽位 | 闭包读到的路径 | 本轮结果 | 返回后的槽位 |
|---|---|---|---|---|
| A | `worker-a` | `request` | `Pending` | `worker-a` |
| B | `worker-b` | `request` | `Ready(())` | `worker-b` |

能跨线程转交的是满足 `Send` 的任务。`move` 闭包带走了 `task`，包括保存请求身份的 `Span` 和指向状态机的 `Pin<Box<…>>`。被固定的状态机仍在同一个堆地址。每轮临时创建的恢复守卫已经在原线程析构。对照 [21 的工作窃取][p21-steal]，这里把执行器可能做的线程切换固定下来，便于逐步观察。

**回看**　[21 · 哪些任务可以跨工作线程调度][p21-future]

<a id="propagation"></a>

### 3　为什么提交子任务时要再绑定一次

`tokio::spawn` 会单独调度任务，不保证使用调用者当下的线程局部值。`measure(body)` 只是构造一个 Future，构造时并未执行异步函数体。`handle` 必须趁自己的路径仍然生效，先用 `Span::current()` 取得一个拥有路径的句柄，再传给 `measure(body).instrument(parent)`。

一次可能的执行如下。每个单元格中的路径都表示当前线程正在轮询的那一层。

| 轮询 | 最深入时看到什么 | 交还执行器时 |
|---|---|---|
| 请求 1 提交子任务，等待 `JoinHandle` | `http-1/handle` | 恢复为空 |
| 请求 2 也等待自己的子任务 | `http-2/handle` | 恢复为空 |
| 请求 1 的子任务执行 `yield_now().await` | `http-1/handle/measure` | 先恢复父路径，再恢复为空 |
| 请求 1 的子任务恢复并完成 | `http-1/handle/measure` | 逐层恢复为空 |
| 请求 1 的父任务继续 | `http-1/handle` | 恢复为空 |

`yield_now` 提供一次让出机会，不保证哪条任务接下来运行。[tests/context.rs](https://github.com/jichen2002/rust-by-reading/blob/master/projects/23-mini-tracing/tests/context.rs) 刻意使用 `Barrier::new(2)`，让两条 Tokio 任务都到达屏障后才允许继续。每条任务还各自提交一条未绑定和一条绑定过的子任务，检查第一条得到 `None`，第二条保留原路径。

**回看**　[07 · `async move` 怎样把环境交给任务][p07-tasks]

<a id="nested-result"></a>

`main` 按输入顺序保存句柄。`task.await` 产生 `Result<io::Result<[String; 3]>, JoinError>`。`map_err(io::Error::other)` 转换外层任务错误，第一个 `?` 取出内层结果，第二个 `?` 取出三行报告。它们都成功后才开始写标准输出。所以真实执行可以交错，输出仍然按请求分组。

**回看**　[22 · 拆开超时和业务失败两层 `Result`][p22-layers]

<a id="join"></a>

#### `try_join!` 提前返回，另一条任务会停吗？

[交错测试](https://github.com/jichen2002/rust-by-reading/blob/master/projects/23-mini-tracing/tests/context.rs) 先调用两次 `tokio::spawn`。`a` 和 `b` 的类型都是 `JoinHandle<()>`，对应两个已提交的任务。此时 `tokio::try_join!(a, b)` 在当前测试任务中轮询**两个句柄**，每个句柄等待完成后给出 `Result<(), JoinError>`。

| 句柄报告什么 | 宏的结果 | 另一方会怎样 |
|---|---|---|
| 一个返回 `Ok(())` | 还要等待另一个，两者成功才返回 `Ok(((), ()))` | 已完成的结果由宏保留，另一方仍有机会运行 |
| 一个返回 `Err(error)` | 可立即返回 `Err(error)` | 若另一个任务尚未完成，按值传入的句柄会被丢弃，任务脱离该句柄继续由运行时管理 |

例如一方在到达屏障前 panic，另一方就等不到它了。提前返回能让测试报告错误。要主动请求取消一个仍在运行的任务，需要保留句柄并调用 `abort()` 等方法。运行时关闭时，未完成的异步任务仍可能被取消。

`try_join_error_leaves_the_other_task_running` 用两条 [`oneshot` 通道](https://docs.rs/tokio/latest/tokio/sync/oneshot/index.html) 固定先后次序。第一个任务被显式取消。第二个任务要等到 `try_join!` 返回错误后才会收到放行消息，它还能通过另一条通道回复“完成”。对照 [22 的 `join!` 与 `JoinSet`][p22-tasks]，判断取消行为前，先看传给宏的是哪种 Future，以及任务由谁持有。

**回看**　[07 · 取消等待和中断探测的区别][p07-cancel] · [22 · 区分业务超时与任务取消][p22-join-error]

<a id="attribute"></a>

### 4　属性宏把哪段代码包了起来

打开 [macros/src/lib.rs](https://github.com/jichen2002/rust-by-reading/blob/master/projects/23-mini-tracing/macros/src/lib.rs)。`[lib] proc-macro = true` 让编译器在构建时加载这个独立 crate。主库通过 `pub use` 重新导出两个入口。宏 crate 只生成路径和语法，应用程序在运行时才真的调用主库。依赖方向保持单向。

`#[proc_macro_attribute]` 修饰的宏函数接收两段 `TokenStream`。第一段是属性的参数，第二段是被修饰的整个函数。`syn::parse_macro_input!(item as ItemFn)` 把输入解析成函数语法树，`syn` 的 `full` 功能提供 `ItemFn`。若函数不是安全的异步函数或提供了多余参数，`syn::Error::new_spanned` 会把诊断定位到函数签名。

测试中的输入如下。代码依赖项目里的 `current` 和 Tokio，片段只用于对照。

```text
#[instrument]
async fn sample() -> String {
    tokio::task::yield_now().await;
    current()
}
```

忽略格式与源码位置信息后，生成的函数等价于下面的写法。

```text
async fn sample() -> String {
    ::mini_tracing::Instrument::instrument(
        async move {
            tokio::task::yield_now().await;
            current()
        },
        ::mini_tracing::Span::child(stringify!(sample)),
    ).await
}
```

`parse_quote!` 将模板解析为新的函数体。`#body` 和 `#name` 是 quote 的插值位置，分别放回原函数体和函数名标识符。`stringify!` 在编译期把标识符变成文本 `"sample"`。`quote!(#function).into()` 最终把改好的语法树转换回编译器接收的 token 流。

原签名和外层 `async` 还在，因此 `Span::child` 直到首次轮询才读取父路径。外层绑定父路径后再轮询内层，子跨度正好读到它。`async move` 包住原函数体，其内部的 `?` 或 `return` 会结束这一层，外面直接等待并传回原结果。测试 `expanded_form_uses_parent_at_first_poll` 在没有父跨度时先构造两份 Future，等到绑定 `request` 再轮询，宏版本和手写版本都会得到 `request/sample`。

宏使用 `::mini_tracing` 绝对路径。库中 `extern crate self as mini_tracing;` 让这个绝对路径在库本身的测试里也能解析。如果下游修改依赖名，还需显式保留同名路径。本例聚焦安全的普通异步函数，没有处理任意依赖改名或所有属性组合。

**回看**　[14 · 从词法单元识别结构体和字段][p14-tokens]

<a id="function-macro"></a>

### 5　函数式过程宏只替换一个表达式

`const ROOT: &str = span_name!(" HTTP ");` 经展开得到 `const ROOT: &str = "http";`。`#[proc_macro]` 入口接收一份 `TokenStream`，里面是调用时写在分隔符内的词法单元。`LitStr` 要求整个输入是一个字符串字面量，`value()` 先解析转义，`trim` 去掉两端空白，`to_ascii_lowercase` 转换 ASCII 大写字母。`bytes().all(…)` 逐字节检查允许字符，遇到第一个非法字节就停止。空迭代器调用 `all` 会得到 `true`，故还要单独拒绝空名字。

`quote!(#value)` 把处理后的字符串生成为字面量。路径中的固定前缀无需运行时再校验。`span_name!("bad/name")` 会在编译期间失败，运行中拼出的编号则由样例程序负责。主库的两个 `compile_fail` 文档测试分别检查非法名称和把属性放到同步函数上的错误。

回看 [13 的声明宏展开][p13-expand] 和 [14 的派生宏入口][p14-tokens]，从输入和输出区分这四种写法。

| 形式 | 输入与输出 |
|---|---|
| `macro_rules!` 声明式宏 | 按模式匹配 token 并展开模板 |
| `#[derive(…)]` 派生过程宏 | 读取类型定义，额外生成实现等条目 |
| `#[instrument]` 属性过程宏 | 读取参数和被修饰条目，以新条目替换原条目 |
| `span_name!(…)` 函数式过程宏 | 读取括号内的 token，在调用处生成表达式 |

### 核对依据

- 标准库的 [thread_local!](https://doc.rust-lang.org/std/macro.thread_local.html)、[RefCell::replace](https://doc.rust-lang.org/std/cell/struct.RefCell.html#method.replace)、[Drop](https://doc.rust-lang.org/std/ops/trait.Drop.html)、[Pin](https://doc.rust-lang.org/std/pin/)。
- [Tokio spawn](https://docs.rs/tokio/latest/tokio/task/fn.spawn.html)、[Barrier](https://docs.rs/tokio/latest/tokio/sync/struct.Barrier.html)、[try_join!](https://docs.rs/tokio/latest/tokio/macro.try_join.html)、[JoinHandle](https://docs.rs/tokio/latest/tokio/task/struct.JoinHandle.html) 和真实追踪库的 [Instrument](https://docs.rs/tracing/latest/tracing/trait.Instrument.html)。
- [Rust Reference 过程宏](https://doc.rust-lang.org/reference/procedural-macros.html)、[syn::ItemFn](https://docs.rs/syn/2/syn/struct.ItemFn.html)、[quote 插值](https://docs.rs/quote/1/quote/macro.quote.html)。

[lookup]: ../../READING.md#lookup
[p07-cancel]: ../07-httpcheck/GUIDE.md#cancel
[p07-tasks]: ../07-httpcheck/GUIDE.md#tasks
[p10-borrow]: ../10-treefs/GUIDE.md#borrow
[p13-expand]: ../13-logmacro/GUIDE.md#expand
[p14-tokens]: ../14-derive-builder/GUIDE.md#tokens
[p16-drop]: ../16-object-pool/GUIDE.md#drop
[p19-local]: ../19-mini-executor/GUIDE.md#local
[p19-pin]: ../19-mini-executor/GUIDE.md#pin
[p21-future]: ../21-mini-runtime/GUIDE.md#future
[p21-steal]: ../21-mini-runtime/GUIDE.md#steal
[p22-join-error]: ../22-mini-service/GUIDE.md#join-error
[p22-layers]: ../22-mini-service/GUIDE.md#layers
[p22-order]: ../22-mini-service/GUIDE.md#order
[p22-tasks]: ../22-mini-service/GUIDE.md#tasks
[r-cancel]: ../../READING.md#r-cancel
[r-guards]: ../../READING.md#r-guards
[r-macros]: ../../READING.md#r-macros
[r-tasks]: ../../READING.md#r-tasks
[r-trace]: ../../READING.md#r-trace
