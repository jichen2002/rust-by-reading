## 为什么 handle 结束时，路径里没有 measure？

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

`RefCell<Option<Span>>` 可以拆成三层。

- `Span(Arc<str>)` 是元组结构体。`Span::clone` 克隆原子引用计数句柄，共享同一份路径文本。创建子路径则要分配新文本。
- `Option<Span>` 区分有当前路径与 `None`。未绑定的独立任务也可以合法运行。
- `RefCell` 允许通过共享引用更新槽位，运行时检查借用冲突。`CURRENT.with(|slot| …)` 借给闭包当前线程的槽位。`slot.borrow().clone()` 克隆内部的 `Option<Span>`，闭包返回时短借用就结束。

`Span::enter` 通过 `slot.replace(Some(self.clone()))` 安装新值并取回旧值，交给 `Restore`。`impl Drop for Restore` 在守卫离开作用域时用旧值替换回去。`drop(&mut self)` 只能可变借用守卫，`self.0.take()` 将旧 `Option` 取走，在原位留下 `None`。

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

内层 `F` 可能没有实现 `Unpin`，`Box::pin` 保证它不随外层句柄移动。`type Output = F::Output` 让包装前后的异步结果类型一致。这里保留具体的泛型 `F`，没有使用 `dyn Future`。每个这样的包装仍有一次堆分配。

`Pending` 返回时已经恢复槽位，所以此后取消并丢弃 Future 也不会遗留它的上下文。若轮询发生 panic 并展开调用栈，守卫同样会析构。进程直接中止时没有这项保证。这个简化实现只在轮询期间安装跨度，内部 Future 的析构函数没有额外的进入逻辑。

<a id="migration"></a>

#### 如果下一次轮询换了一条线程呢？

看 [lib.rs](https://github.com/jichen2002/rust-by-reading/blob/master/projects/23-mini-tracing/src/lib.rs) 的 `span_follows_the_future_between_threads`。为了让迁移一定发生，测试手动安排两轮 `poll`，第一轮结束后才把同一个任务交给新线程。`poll_fn` 把闭包封装成 Future，闭包捕获的 `first` 记录是否已经让出过一次。

| 线程 | 调用前的槽位 | 闭包读到的路径 | 本轮结果 | 返回后的槽位 |
|---|---|---|---|---|
| A | `worker-a` | `request` | `Pending` | `worker-a` |
| B | `worker-b` | `request` | `Ready(())` | `worker-b` |

能跨线程转交的是满足 `Send` 的任务。`move` 闭包带走了 `task`，包括保存请求身份的 `Span` 和指向状态机的 `Pin<Box<…>>`。被固定的状态机仍在同一个堆地址。每轮临时创建的恢复守卫已经在原线程析构。对照 [21 的工作窃取](https://github.com/jichen2002/rust-by-reading/blob/master/projects/21-mini-runtime/GUIDE.md#steal)，这里把执行器可能做的线程切换固定下来，便于逐步观察。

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

`main` 按输入顺序保存句柄。`task.await` 产生 `Result<io::Result<[String; 3]>, JoinError>`。`map_err(io::Error::other)` 转换外层任务错误，第一个 `?` 取出内层结果，第二个 `?` 取出三行报告。它们都成功后才开始写标准输出。所以真实执行可以交错，输出仍然按请求分组。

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

<a id="function-macro"></a>

### 5　函数式过程宏只替换一个表达式

`const ROOT: &str = span_name!(" HTTP ");` 经展开得到 `const ROOT: &str = "http";`。`#[proc_macro]` 入口只有一份输入 token。`LitStr` 要求整个输入是一个字符串字面量，`value()` 先解析转义，`trim` 去掉两端空白，`to_ascii_lowercase` 转换 ASCII 大写字母。`bytes().all(…)` 逐字节检查允许字符，遇到第一个非法字节就停止。空迭代器调用 `all` 会得到 `true`，故还要单独拒绝空名字。

`quote!(#value)` 把处理后的字符串生成为字面量。路径中的固定前缀无需运行时再校验。`span_name!("bad/name")` 会在编译期间失败，运行中拼出的编号则由样例程序负责。主库的两个 `compile_fail` 文档测试分别检查非法名称和把属性放到同步函数上的错误。

把这两个宏放回前面读过的宏体系，可以看到它们各自获得什么输入。

| 形式 | 输入与输出 |
|---|---|
| `macro_rules!` 声明式宏 | 按模式匹配 token 并展开模板 |
| `#[derive(…)]` 派生过程宏 | 读取类型定义，额外生成实现等条目 |
| `#[instrument]` 属性过程宏 | 读取参数和被修饰条目，以新条目替换原条目 |
| `span_name!(…)` 函数式过程宏 | 读取括号内的 token，在调用处生成表达式 |

### 核对依据

- 标准库的 [thread_local!](https://doc.rust-lang.org/std/macro.thread_local.html)、[RefCell::replace](https://doc.rust-lang.org/std/cell/struct.RefCell.html#method.replace)、[Drop](https://doc.rust-lang.org/std/ops/trait.Drop.html)、[Pin](https://doc.rust-lang.org/std/pin/)。
- [Tokio spawn](https://docs.rs/tokio/latest/tokio/task/fn.spawn.html)、[Barrier](https://docs.rs/tokio/latest/tokio/sync/struct.Barrier.html) 和真实追踪库的 [Instrument](https://docs.rs/tracing/latest/tracing/trait.Instrument.html)。
- [Rust Reference 过程宏](https://doc.rust-lang.org/reference/procedural-macros.html)、[syn::ItemFn](https://docs.rs/syn/2/syn/struct.ItemFn.html)、[quote 插值](https://docs.rs/quote/1/quote/macro.quote.html)。
