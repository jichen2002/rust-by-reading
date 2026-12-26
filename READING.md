# 阅读路径与知识索引

**手边有一段代码**，直接[按符号、标准库或第三方库查找](#lookup)。例如，看到 `for<'a>` 可以跳到 [12 · 回调签名][p12-hrtb]，和 [22 · 按借用选择返回类型][p22-gat] 对照。

**想追一个问题**，从下面选一条路线。每个编号都直达导读中的一处讲解。按段落顺序读，观察例子换了什么条件、结论为什么随之改变。各篇都能单独读，无需先跑完之前的程序。

| 从哪里开始 | 阅读路线 |
|---|---|
| 读懂签名与表达式 | [借用与所有权](#r-values) · [生命周期](#r-lifetime) · [惰性迭代](#r-iter) |
| 组合函数和类型 | [错误与短路](#r-errors) · [闭包捕获](#r-closures) · [泛型与关联类型](#r-types) · [静态与动态分发](#r-dispatch) |
| 管理资源和生成代码 | [守卫与析构](#r-guards) · [内存与 FFI](#r-memory) · [宏展开](#r-macros) |
| 线程、任务和调度 | [线程与关闭](#r-threads) · [任务与所有权](#r-tasks) · [Future 与唤醒](#r-poll) |
| 异步服务 | [同步与异步 IO](#r-network) · [并发限制](#r-limits) · [取消与回执](#r-cancel) · [跨任务追踪](#r-trace) |
| 验证行为 | [测试与边界](#r-tests) |

## 顺着一个问题读

<a id="r-values"></a>

### 同一行日志，有时能借，为什么有时要复制？

[01 · 统计结果][p01-borrow]只有三个数，原文可以立刻释放。[02 · 搜索结果][p02-borrow]存着切片，原文要保留到最后一次使用。接着让输入变成[04 · 反复清空的行缓冲区][p04-buffer]，再让匹配行[06 · 随报告离开工作线程][p06-tasks]，看谁还能替结果保管字节。

<a id="r-lifetime"></a>

### 借用要持续到哪里，签名里该写哪个 `'a`？

先用 [02 · 交换两行代码][p02-last-use]找出最后使用点，再看[16 · 拿走对象的守卫][p16-lifetime]依然借用了谁。最后读 [17 · 省略生命周期的反例][p17-guard-lifetime]，区分 `&self`、条件变量和锁守卫这三份借用。

<a id="r-iter"></a>

### 构造一条迭代链，会读到第几行？

从 [01 · 消费迭代器][p01-iter]到 [02 · 只取第一条匹配][p02-fn-traits]，观察谁在调用 `next`。在 [04 · 三种遍历][p04-iter]里确定每次取出的类型，再跟 [11 · 首个区间读两行][p11-next]和 [11 · 用计数器观察上游][p11-inspect]核对实际读取量。

<a id="r-errors"></a>

### 遇到坏数据，谁能决定是否继续？

从 [01 · 入口的问号][p01-input]追到 [03 · 解析和乘法的两次检查][p03-error]。比较 [05 · 收集全部结果或跳过坏行][p05-collect]与 [09 · 抹去失败原因][p09-capacity]。最后看 [10 · 成功却没有输出][p10-execute]，区分 `Err` 和 `Ok(None)`。

<a id="r-closures"></a>

### 竖线之间没有这个变量，它从哪里来？

先拆开 [02 · 过滤条件里的 `query`][p02-filter] 和 [05 · 无参闭包里的 `self`][p05-capture-self]。再用 [06 · 三种调用 trait][p06-capture]区分取得环境和使用环境，最后把 [16 · 捕获了变量的闭包][p16-fn-pointer]交给只接受 `fn` 的位置，看编译器为什么拒绝。

<a id="r-types"></a>

### 谁选定输入类型，谁决定输出类型？

从 [03 · `parse::<Span>()` 选定的错误类型][p03-inference]到 [04 · `R: BufRead`][p04-generic]，再看 [09 · 为什么只给部分方法加约束][p09-bounds]。读 [12 · 请求与响应][p12-associated]和 [12 · 每次调用的新借用][p12-hrtb]后，对照 [22 · 响应随借用变化的 GAT 示例][p22-gat]。报价命令本身返回拥有数据的结果。

<a id="r-dispatch"></a>

### 签名隐藏了具体类型，调用时还要查虚表吗？

先看 [04 · 参数和返回位置的 `impl Trait`][p04-generic]，再看 [08 · 各分支统一成 `Response`][p08-response]。换成 [12 · 两种分发方式][p12-dispatch]，最后对照 [22 · 测试中的异步服务列表][p22-dyn]，分别定位服务方法和 Future 的动态分发。

<a id="r-guards"></a>

### 提前返回或挂起时，谁归还资源？

先看 [10 · 目录树的运行时借用][p10-borrow]何时结束。跟踪 [16 · 从池中取走的对象][p16-checkout]和 [16 · 第二次申请失败时的归还][p16-drop]。再看 [22 · 超时后归还许可][p22-order]，最后看 [23 · 为什么每次轮询都要恢复上下文][p23-instrument]。

<a id="r-memory"></a>

### 知道一段数据的地址，就能读取它吗？

先把 [01 · 读入文本][p01-input]换成 [18 · 原样读入字节][p18-input]。再看 [15 · 容量和已初始化长度][p15-invariant]怎样决定 [15 · 能借出多长的切片][p15-slice]。回到 [18 · 传入裸指针的安全前提][p18-safety]和 [18 · 尚未初始化的输出][p18-uninit]，核对什么时候才允许读。

<a id="r-macros"></a>

### 同样写一个感叹号或属性，编译器拿到了什么？

先看 [05 · 使用现成的派生宏][p05-derive]，再分别读 [13 · 按宏规则重复生成字段][p13-expand]和 [14 · 解析结构体的词法单元][p14-tokens]。最后比较 [23 · 改写异步函数][p23-attribute]与 [23 · 把表达式换成字面量][p23-function-macro]，看哪些工作在编译时结束。

<a id="r-threads"></a>

### 队列暂时空了，工作线程应该等还是退出？

比较 [06 · 在接收端等待][p06-queue]和 [17 · 在条件变量上等待][p17-wait]。再沿 [17 · 解析失败后关闭队列][p17-close]读到 [08 · 停止接收与排空][p08-shutdown]，最后对照 [21 · 执行器取消未完成的任务][p21-shutdown]。三处的退出承诺不同。

<a id="r-tasks"></a>

### 任务可以借用提交者栈上的值吗？

读 [06 · `T: 'static` 的边界][p06-static]和 [07 · Tokio 任务捕获的值][p07-tasks]，再看 [19 · 单线程执行器借用局部变量][p19-local]依靠什么约束。对照 [21 · 可在线程间传递的任务][p21-future]与 [23 · 下一轮换线程的测试][p23-migration]，把 `Send` 和 `Pin` 分开判断。

<a id="r-poll"></a>

### 一次 `.await` 背后，谁安排下一次轮询？

从 [07 · 构造和等待 Future][p07-future]进入 [19 · 第一次返回 Pending][p19-yield-once]，依次读 [19 · 固定指针][p19-pin]与 [19 · 唤醒句柄][p19-wake]。再换成 [20 · TCP 就绪事件][p20-waker]，最后看 [21 · 唤醒早于 Pending 时的状态表][p21-states]。

<a id="r-network"></a>

### 一条连接暂时没数据，为什么还能服务另一条？

从 [04 · 同步读行][p04-buffer]到 [07 · Tokio 的异步读写][p07-local-io]，先看调用者如何等。再读 [20 · 非阻塞连接上的短写][p20-partial]和 [20 · 用完轮询预算后的自唤醒][p20-budget]，看手写 Future 如何保存进度。

<a id="r-limits"></a>

### 线程数、在途任务、累计额度和并发许可分别限制什么？

先读 [06 · 提交与输出的次序][p06-order]，再看 [07 · 提交前限制在途任务][p07-limit]。对照 [12 · 每次转交扣一次额度][p12-layers]和 [22 · 归还并发许可并计算超时][p22-order]。最后从 [22 · 每行一个任务][p22-tasks]确认等待许可的请求占用哪些资源。

<a id="r-cancel"></a>

### 不再等结果，工作还会继续吗？

先看 [07 · 中断一批探测][p07-cancel]，再对照 [08 · 写命令入队后丢弃回信接收端][p08-cancel]。到 [22 · 任务回收的三种结果][p22-join-error]分清超时和取消，最后看 [23 · 丢弃另一份 JoinHandle][p23-join] 后任务还能否送回消息。

<a id="r-trace"></a>

### 任务换线程，或在同一线程交错，身份会串吗？

先看 [19 · 跨 `.await` 保留 `RefMut` 的风险][p19-local]，再跟踪 [23 · 一次轮询的进入与恢复][p23-instrument]。用 [21 · 工作窃取][p21-steal]理解 [23 · 为什么下一轮可能换线程][p23-migration]，最后检查 [23 · 子任务怎样取得父任务的上下文][p23-propagation]。

<a id="r-tests"></a>

### 程序输出正确，能说明内部行为也正确吗？

从 [01 · 子进程输出与退出状态][p01-process-test]到 [02 · 内容相同却来自不同位置的切片][p02-tests]，再看 [05 · 模块内测试能直接制造的错误][p05-testing]。[08 · 三次启动、两次重启][p08-restart-test]检验持久化，关键在于控制临时目录和服务各自的寿命。

<a id="lookup"></a>

## 按符号、标准库或第三方库查找

同一行里，编号较小的例子通常先解释写法，后面的例子再讨论约束和边界。找同名方法时，先看调用它的值是什么类型。

### 读符号和类型

| 要找的概念 | 直接看讲解 |
|---|---|
| 路径、模块、可见性 | [01 · `::` 与 `use`][p01-notation] · [02 · 同包的命令和库][p02-cli] · [05 · `mod`、`crate`、`pub(super)`][p05-modules] · [07 · `pub(crate)`][p07-cli] |
| 表达式与模式 | [01 · 分号、`()` 和元组解构][p01-tuple] · [02 · `let … else` 与 `match`][p02-cli] · [08 · 匹配守卫][p08-match-guard] · [08 · 参数模式][p08-extract] · [19 · 可变引用解构][p19-slot] |
| 借用与复制 | [01 · `&String` 转 `&str`][p01-borrow] · [02 · `&'a str`][p02-borrow] · [02 · 借用能否离开块][p02-scope] · [11 · `Copy` 与 `copied`][p11-array-copy] · [19 · 最后使用点][p19-slot] |
| 可变重借用 | [08 · `Read::take`][p08-read-limit] · [13 · `&mut *out`][p13-reborrow] · [20 · `Pin::new(&mut *task)`][p20-reborrow] |
| 生命周期与约束 | [02 · NLL][p02-last-use] · [02 · `use<…>` 精确捕获][p02-scope] · [06 · `'static` 的三种读法][p06-static] · [12 · `for<'a>`][p12-hrtb] · [16 · `Guard<'pool, T>`][p16-lifetime] · [17 · 输出省略规则][p17-guard-lifetime] |
| 泛型与关联类型 | [03 · `Self::Err`、完全限定语法][p03-inference] · [04 · `where` 与 `impl Trait`][p04-generic] · [11 · 上下游的 `Item`][p11-item] · [11 · `I::Item` 与返回类型推断][p11-first] · [12 · 关联类型][p12-associated] · [14 · 常量泛型][p14-generics] · [22 · GAT][p22-gat] |
| 实现与分发 | [03 · `impl`、`PartialEq` 与 `Eq`][p03-parse] · [03 · 孤儿规则][p03-orphan] · [06 · `Box<dyn FnOnce()>`][p06-job] · [12 · 虚表][p12-dispatch] · [22 · 异步 trait][p22-service] · [22 · `dyn Future`][p22-dyn] |
| 闭包和函数指针 | [02 · `&&str`][p02-filter] · [02 · 捕获与调用][p02-fn-traits] · [05 · 借用 `self`][p05-capture-self] · [06 · `Fn`、`FnMut`、`FnOnce`][p06-capture] · [16 · `fn`][p16-fn-pointer] |
| 宏与属性 | [01 · `writeln!`][p01-output] · [05 · `derive`][p05-derive] · [13 · `macro_rules!`][p13-match] · [13 · 重复展开][p13-expand] · [13 · `$crate` 与卫生][p13-hygiene] · [14 · `TokenStream`][p14-tokens] · [23 · 属性宏][p23-attribute] · [23 · 函数式过程宏][p23-function-macro] |

### 沿着标准库找用法

| 要找的概念 | 直接看讲解 |
|---|---|
| 输入输出和解析 | [01 · `io::Result`][p01-input] · [03 · `checked_mul`][p03-error] · [03 · `Display`][p03-display] · [04 · `ok_or_else` 与 `all`][p04-args] · [04 · `BufRead`][p04-generic] · [04 · `read_line` 与 `clear`][p04-buffer] · [18 · `read_to_end`][p18-input] · [22 · `Into`][p22-input] · [22 · `TryInto`][p22-nonzero] |
| 错误与短路 | [05 · `?` 在闭包里][p05-map] · [05 · `collect::<Result<…>>()`][p05-collect] · [05 · `From` 与错误链][p05-output] · [09 · `Result::ok`][p09-capacity] · [10 · `Result<Option<T>, E>`][p10-execute] · [10 · `split_once` 与 `ok_or`][p10-split] · [11 · 错误作为一项][p11-parse-item] · [14 · 两个阶段的 `?`][p14-error-stages] |
| 函数式组合 | [01 · `count`][p01-iter] · [02 · `filter`][p02-filter] · [02 · 惰性搜索中的 `move`][p02-lazy] · [04 · `into_iter`][p04-iter] · [05 · `max_by_key`][p05-query] · [05 · 三种 `map`][p05-fold] · [05 · `and_then`][p05-and-then] · [05 · `fold`][p05-reduce] · [11 · `next`][p11-next] · [11 · `take`][p11-lazy] · [11 · `inspect`][p11-inspect] |
| 容器与共享 | [08 · 内存表][p08-memory] · [09 · `HashMap` 与 `VecDeque`][p09-bounds] · [09 · `Borrow<Q>`][p09-borrow] · [09 · 字段拆借][p09-fields] · [09 · 更新访问顺序的代价][p09-cost] · [10 · `Rc`、`Weak`][p10-owners] · [10 · `RefCell`][p10-borrow] · [10 · 守卫释放][p10-walk] · [11 · `Cell`][p11-inspect] |
| 内存与守卫 | [09 · `?Sized`][p09-borrow] · [15 · `Sized` 与 ZST][p15-sized] · [15 · `PhantomData`][p15-marker] · [15 · `Layout` 与扩容][p15-allocation] · [15 · 裸指针读写][p15-unsafe] · [15 · `from_raw_parts`][p15-slice] · [15 · 析构][p15-drop] · [16 · 借出][p16-checkout] · [16 · `DerefMut`][p16-deref] · [16 · 归还][p16-drop] |
| 线程与锁 | [06 · `drain(..)`][p06-ranges] · [06 · `Arc`][p06-tasks] · [06 · `Mutex` 和 `mpsc`][p06-queue] · [06 · `join`][p06-shutdown] · [17 · `Condvar`][p17-wait] · [17 · `thread::scope`][p17-close] · [17 · `Send` 与 `Sync`][p17-send] · [17 · `Relaxed`][p17-ordering] · [21 · 限制执行器跨线程移动][p21-owner] |
| 测试与诊断 | [01 · `Command` 与 EOF][p01-process-test] · [03 · `ExitCode`][p03-cli-result] · [04 · `Cursor` 与刷新失败][p04-io-test] · [05 · `cfg(test)` 和原始字符串][p05-testing] · [06 · 通道放行][p06-gate] · [15 · `catch_unwind`][p15-drop-count] · [17 · 并发收集][p17-consumers] |

### 按依赖与运行时查找

| 要找的概念 | 直接看讲解 |
|---|---|
| Cargo、clap、serde | [05 · feature 与派生宏][p05-derive] · [05 · `serde_json::from_str`][p05-parse] · [05 · `to_writer`][p05-output] · [13 · 字段序列化][p13-fields-json] · [13 · 写入器重借用][p13-reborrow] |
| syn、quote、过程宏 | [14 · Builder 调用][p14-call] · [14 · 解析输入][p14-tokens] · [14 · `split_for_impl`][p14-generics] · [14 · `quote!` 和手写展开][p14-expanded] · [23 · 改写函数][p23-attribute] · [23 · `LitStr`][p23-function-macro] |
| C ABI 与构建脚本 | [18 · `repr(C)` 与 `extern`][p18-abi] · [18 · `unsafe` 的边界][p18-safety] · [18 · `MaybeUninit`][p18-uninit] · [18 · `cc` 和 `build.rs`][p18-build] |
| reqwest 与 Axum | [07 · `send().await?`][p07-request] · [07 · `Client`][p07-client] · [08 · 路由与通道][p08-http] · [08 · 提取器][p08-extract] · [08 · `oneshot`][p08-reply] · [08 · `IntoResponse`][p08-response] |
| 持久化与恢复 | [08 · CRC32 与同步][p08-journal] · [08 · 日志重放][p08-replay] · [08 · 未确认的写入][p08-cancel] · [08 · 正常关闭与故障退出][p08-shutdown] · [08 · `tempfile`][p08-restart-test] |
| Tokio 与并发策略 | [07 · `spawn`][p07-tasks] · [07 · `JoinSet`][p07-limit] · [07 · `select!`][p07-cancel] · [12 · 中间件顺序][p12-layers] · [22 · 服务类型与 `timeout` 的嵌套结果][p22-layers] · [22 · `Semaphore` 许可与排队时间][p22-order] · [22 · `join!`][p22-tasks] · [22 · `JoinError`][p22-join-error] · [23 · `try_join!`][p23-join] |
| Future 和调度 | [07 · `.await`][p07-future] · [19 · 登记任务][p19-submit] · [19 · `Poll::Pending`][p19-yield-once] · [19 · `Pin` 和 `Unpin`][p19-pin] · [19 · `Wake`][p19-wake] · [21 · `Future::Output`][p21-future] · [21 · 逐轮调度][p21-poll] · [21 · `Waker::from`][p21-wake] · [21 · `Arc` 的层数][p21-ticket] · [21 · 唤醒合并][p21-states] · [21 · 工作窃取][p21-steal] · [21 · 任务回收][p21-shutdown] |
| TCP 与 mio | [07 · `AsyncReadExt` 等扩展 trait][p07-local-io] · [20 · `Poll` 和 `Events`][p20-reactor] · [20 · `WouldBlock`][p20-partial] · [20 · `Token` 和唤醒][p20-waker] · [20 · 公平性][p20-budget] |
| 上下文传递 | [23 · 线程局部状态][p23-span] · [23 · `thread_local!` 与 `const`][p23-tls] · [23 · 包装 `poll`][p23-instrument] · [23 · 跨线程恢复][p23-migration] · [23 · 子任务绑定][p23-propagation] · [23 · 双问号 `??`][p23-nested-result] |

[p01-borrow]: projects/01-textstat/GUIDE.md#borrow
[p01-input]: projects/01-textstat/GUIDE.md#input
[p01-iter]: projects/01-textstat/GUIDE.md#iter
[p01-notation]: projects/01-textstat/GUIDE.md#notation
[p01-output]: projects/01-textstat/GUIDE.md#output
[p01-process-test]: projects/01-textstat/GUIDE.md#process-test
[p01-tuple]: projects/01-textstat/GUIDE.md#tuple
[p02-borrow]: projects/02-minigrep/GUIDE.md#borrow
[p02-cli]: projects/02-minigrep/GUIDE.md#cli
[p02-filter]: projects/02-minigrep/GUIDE.md#filter
[p02-fn-traits]: projects/02-minigrep/GUIDE.md#fn-traits
[p02-last-use]: projects/02-minigrep/GUIDE.md#last-use
[p02-lazy]: projects/02-minigrep/GUIDE.md#lazy
[p02-scope]: projects/02-minigrep/GUIDE.md#scope
[p02-tests]: projects/02-minigrep/GUIDE.md#tests
[p03-cli-result]: projects/03-spanfmt/GUIDE.md#cli-result
[p03-display]: projects/03-spanfmt/GUIDE.md#display
[p03-error]: projects/03-spanfmt/GUIDE.md#error
[p03-inference]: projects/03-spanfmt/GUIDE.md#inference
[p03-orphan]: projects/03-spanfmt/GUIDE.md#orphan
[p03-parse]: projects/03-spanfmt/GUIDE.md#parse
[p04-args]: projects/04-tail/GUIDE.md#args
[p04-buffer]: projects/04-tail/GUIDE.md#buffer
[p04-generic]: projects/04-tail/GUIDE.md#generic
[p04-io-test]: projects/04-tail/GUIDE.md#io-test
[p04-iter]: projects/04-tail/GUIDE.md#iter
[p05-and-then]: projects/05-slowlog/GUIDE.md#and-then
[p05-capture-self]: projects/05-slowlog/GUIDE.md#capture-self
[p05-collect]: projects/05-slowlog/GUIDE.md#collect
[p05-derive]: projects/05-slowlog/GUIDE.md#derive
[p05-fold]: projects/05-slowlog/GUIDE.md#fold
[p05-map]: projects/05-slowlog/GUIDE.md#map
[p05-modules]: projects/05-slowlog/GUIDE.md#modules
[p05-output]: projects/05-slowlog/GUIDE.md#output
[p05-parse]: projects/05-slowlog/GUIDE.md#parse
[p05-query]: projects/05-slowlog/GUIDE.md#query
[p05-reduce]: projects/05-slowlog/GUIDE.md#reduce
[p05-testing]: projects/05-slowlog/GUIDE.md#testing
[p06-capture]: projects/06-pargrep/GUIDE.md#capture
[p06-gate]: projects/06-pargrep/GUIDE.md#gate
[p06-job]: projects/06-pargrep/GUIDE.md#job
[p06-order]: projects/06-pargrep/GUIDE.md#order
[p06-queue]: projects/06-pargrep/GUIDE.md#queue
[p06-ranges]: projects/06-pargrep/GUIDE.md#ranges
[p06-shutdown]: projects/06-pargrep/GUIDE.md#shutdown
[p06-static]: projects/06-pargrep/GUIDE.md#static
[p06-tasks]: projects/06-pargrep/GUIDE.md#tasks
[p07-cancel]: projects/07-httpcheck/GUIDE.md#cancel
[p07-cli]: projects/07-httpcheck/GUIDE.md#cli
[p07-client]: projects/07-httpcheck/GUIDE.md#client
[p07-future]: projects/07-httpcheck/GUIDE.md#future
[p07-limit]: projects/07-httpcheck/GUIDE.md#limit
[p07-local-io]: projects/07-httpcheck/GUIDE.md#local-io
[p07-request]: projects/07-httpcheck/GUIDE.md#request
[p07-tasks]: projects/07-httpcheck/GUIDE.md#tasks
[p08-cancel]: projects/08-kvserve/GUIDE.md#cancel
[p08-extract]: projects/08-kvserve/GUIDE.md#extract
[p08-http]: projects/08-kvserve/GUIDE.md#http
[p08-journal]: projects/08-kvserve/GUIDE.md#journal
[p08-match-guard]: projects/08-kvserve/GUIDE.md#match-guard
[p08-memory]: projects/08-kvserve/GUIDE.md#memory
[p08-read-limit]: projects/08-kvserve/GUIDE.md#read-limit
[p08-replay]: projects/08-kvserve/GUIDE.md#replay
[p08-reply]: projects/08-kvserve/GUIDE.md#reply
[p08-response]: projects/08-kvserve/GUIDE.md#response
[p08-restart-test]: projects/08-kvserve/GUIDE.md#restart-test
[p08-shutdown]: projects/08-kvserve/GUIDE.md#shutdown
[p09-borrow]: projects/09-lru-cache/GUIDE.md#borrow
[p09-bounds]: projects/09-lru-cache/GUIDE.md#bounds
[p09-capacity]: projects/09-lru-cache/GUIDE.md#capacity
[p09-cost]: projects/09-lru-cache/GUIDE.md#cost
[p09-fields]: projects/09-lru-cache/GUIDE.md#fields
[p10-borrow]: projects/10-treefs/GUIDE.md#borrow
[p10-execute]: projects/10-treefs/GUIDE.md#execute
[p10-owners]: projects/10-treefs/GUIDE.md#owners
[p10-split]: projects/10-treefs/GUIDE.md#split
[p10-walk]: projects/10-treefs/GUIDE.md#walk
[p11-array-copy]: projects/11-iterkit/GUIDE.md#array-copy
[p11-first]: projects/11-iterkit/GUIDE.md#first
[p11-inspect]: projects/11-iterkit/GUIDE.md#inspect
[p11-item]: projects/11-iterkit/GUIDE.md#item
[p11-lazy]: projects/11-iterkit/GUIDE.md#lazy
[p11-next]: projects/11-iterkit/GUIDE.md#next
[p11-parse-item]: projects/11-iterkit/GUIDE.md#parse-item
[p12-associated]: projects/12-middleware/GUIDE.md#associated
[p12-dispatch]: projects/12-middleware/GUIDE.md#dispatch
[p12-hrtb]: projects/12-middleware/GUIDE.md#hrtb
[p12-layers]: projects/12-middleware/GUIDE.md#layers
[p13-expand]: projects/13-logmacro/GUIDE.md#expand
[p13-fields-json]: projects/13-logmacro/GUIDE.md#fields-json
[p13-hygiene]: projects/13-logmacro/GUIDE.md#hygiene
[p13-match]: projects/13-logmacro/GUIDE.md#match
[p13-reborrow]: projects/13-logmacro/GUIDE.md#reborrow
[p14-call]: projects/14-derive-builder/GUIDE.md#call
[p14-error-stages]: projects/14-derive-builder/GUIDE.md#error-stages
[p14-expanded]: projects/14-derive-builder/GUIDE.md#expanded
[p14-generics]: projects/14-derive-builder/GUIDE.md#generics
[p14-tokens]: projects/14-derive-builder/GUIDE.md#tokens
[p15-allocation]: projects/15-mini-vec/GUIDE.md#allocation
[p15-drop]: projects/15-mini-vec/GUIDE.md#drop
[p15-drop-count]: projects/15-mini-vec/GUIDE.md#drop-count
[p15-invariant]: projects/15-mini-vec/GUIDE.md#invariant
[p15-marker]: projects/15-mini-vec/GUIDE.md#marker
[p15-sized]: projects/15-mini-vec/GUIDE.md#sized
[p15-slice]: projects/15-mini-vec/GUIDE.md#slice
[p15-unsafe]: projects/15-mini-vec/GUIDE.md#unsafe
[p16-checkout]: projects/16-object-pool/GUIDE.md#checkout
[p16-deref]: projects/16-object-pool/GUIDE.md#deref
[p16-drop]: projects/16-object-pool/GUIDE.md#drop
[p16-fn-pointer]: projects/16-object-pool/GUIDE.md#fn-pointer
[p16-lifetime]: projects/16-object-pool/GUIDE.md#lifetime
[p17-close]: projects/17-bounded-queue/GUIDE.md#close
[p17-consumers]: projects/17-bounded-queue/GUIDE.md#consumers
[p17-guard-lifetime]: projects/17-bounded-queue/GUIDE.md#guard-lifetime
[p17-ordering]: projects/17-bounded-queue/GUIDE.md#ordering
[p17-send]: projects/17-bounded-queue/GUIDE.md#send
[p17-wait]: projects/17-bounded-queue/GUIDE.md#wait
[p18-abi]: projects/18-rust-ffi/GUIDE.md#abi
[p18-build]: projects/18-rust-ffi/GUIDE.md#build
[p18-input]: projects/18-rust-ffi/GUIDE.md#input
[p18-safety]: projects/18-rust-ffi/GUIDE.md#safety
[p18-uninit]: projects/18-rust-ffi/GUIDE.md#uninit
[p19-local]: projects/19-mini-executor/GUIDE.md#local
[p19-pin]: projects/19-mini-executor/GUIDE.md#pin
[p19-slot]: projects/19-mini-executor/GUIDE.md#slot
[p19-submit]: projects/19-mini-executor/GUIDE.md#submit
[p19-wake]: projects/19-mini-executor/GUIDE.md#wake
[p19-yield-once]: projects/19-mini-executor/GUIDE.md#yield-once
[p20-budget]: projects/20-mini-reactor/GUIDE.md#budget
[p20-partial]: projects/20-mini-reactor/GUIDE.md#partial
[p20-reactor]: projects/20-mini-reactor/GUIDE.md#reactor
[p20-reborrow]: projects/20-mini-reactor/GUIDE.md#reborrow
[p20-waker]: projects/20-mini-reactor/GUIDE.md#waker
[p21-future]: projects/21-mini-runtime/GUIDE.md#future
[p21-owner]: projects/21-mini-runtime/GUIDE.md#owner
[p21-poll]: projects/21-mini-runtime/GUIDE.md#poll
[p21-shutdown]: projects/21-mini-runtime/GUIDE.md#shutdown
[p21-states]: projects/21-mini-runtime/GUIDE.md#states
[p21-steal]: projects/21-mini-runtime/GUIDE.md#steal
[p21-ticket]: projects/21-mini-runtime/GUIDE.md#ticket
[p21-wake]: projects/21-mini-runtime/GUIDE.md#wake
[p22-dyn]: projects/22-mini-service/GUIDE.md#dyn
[p22-gat]: projects/22-mini-service/GUIDE.md#gat
[p22-input]: projects/22-mini-service/GUIDE.md#input
[p22-join-error]: projects/22-mini-service/GUIDE.md#join-error
[p22-layers]: projects/22-mini-service/GUIDE.md#layers
[p22-nonzero]: projects/22-mini-service/GUIDE.md#nonzero
[p22-order]: projects/22-mini-service/GUIDE.md#order
[p22-service]: projects/22-mini-service/GUIDE.md#service
[p22-tasks]: projects/22-mini-service/GUIDE.md#tasks
[p23-attribute]: projects/23-mini-tracing/GUIDE.md#attribute
[p23-function-macro]: projects/23-mini-tracing/GUIDE.md#function-macro
[p23-instrument]: projects/23-mini-tracing/GUIDE.md#instrument
[p23-join]: projects/23-mini-tracing/GUIDE.md#join
[p23-migration]: projects/23-mini-tracing/GUIDE.md#migration
[p23-nested-result]: projects/23-mini-tracing/GUIDE.md#nested-result
[p23-propagation]: projects/23-mini-tracing/GUIDE.md#propagation
[p23-span]: projects/23-mini-tracing/GUIDE.md#span
[p23-tls]: projects/23-mini-tracing/GUIDE.md#tls
