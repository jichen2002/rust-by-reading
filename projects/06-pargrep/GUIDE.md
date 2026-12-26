## 从一条路径追到一份报告

**相关路线**　[借用与所有权][r-values] · [闭包捕获][r-closures] · [线程与关闭][r-threads] · [任务与所有权][r-tasks] · [并发限制][r-limits] · [符号与库速查][lookup]

`pargrep` 用两条工作线程查找 `ERROR`。输入依次是 `api.txt` 和 `db.txt`。假设第一个文件读得慢，第二个已经找到了 `ERROR connection refused`。为什么终端上的第一行仍然是第一个文件里的 `ERROR 登录超时`？

从仓库根目录运行这条命令。

```sh
cargo run -q -p pargrep -- 2 ERROR projects/06-pargrep/fixtures/api.txt projects/06-pargrep/fixtures/db.txt
```

```text
projects/06-pargrep/fixtures/api.txt:2:ERROR 登录超时
projects/06-pargrep/fixtures/api.txt:4:ERROR storage full
projects/06-pargrep/fixtures/db.txt:1:ERROR connection refused
```

先跟着 `api.txt` 走一遍。`main.rs` 负责分配文件和输出，`pool.rs` 负责传递工作。一个文件对应一个任务。一次任务做三件事，读文件、筛选、返回一份 `Report`。

| 位置 | 值到了谁手里 | 此时可能在等什么 |
|---|---|---|
| `main` 的 `for path in paths` | 本轮的路径和值为 `ERROR` 的共享句柄即将移入闭包 | 此时还没等这个文件的结果 |
| `pool.submit` | 任务进入公共队列，主线程留下专属接收端 | 队列里的任务可能在等空闲线程 |
| `worker` 调用 `job()` | 一条工作线程拿到任务，调用 `search` | 读文件时可能等待磁盘 |
| `write_reports` | 主线程按提交顺序从各自的结果通道拿到报告 | 第一份未到就等待，第二份可以先留在通道里 |

<a id="ranges"></a>

### 从线程数到线程句柄，三个范围怎么读？

入口先把线程数从 `OsString` 解析为 `usize`。和 [04 的参数解析][p04-args] 一样，`ok_or_else(usage)` 处理无法借成文本的情况，`map_err(|_| usage())` 处理数字解析失败。数字能表示也不代表适合创建线程。以 `size = 2` 为例，在 [pool.rs](https://github.com/jichen2002/rust-by-reading/blob/master/projects/06-pargrep/src/pool.rs) 里依次会看到以下写法。

| 写法 | 选择范围 | 对线程池的作用 |
|---|---|---|
| `(1..=64).contains(&size)` | 从 1 到 64，包含 64 | 2 在允许范围内，取反后不会进入报错分支 |
| `for _ in 0..size` | 0 和 1，右端 2 不计入 | 成功时创建两条工作线程，用 `_` 表示不需要编号 |
| `self.workers.drain(..)` | 两端都省略，选中向量里的全部元素 | 析构时每轮移出一个句柄，按值交给 `join(self)`。循环结束后向量为空 |

最后一行用普通向量也能看出差别。`iter` 只借出元素，`drain` 则在可变借用原向量期间移出元素。下面特意选用不能隐式复制的 `String`。

```rust
let mut workers = vec![String::from("A"), String::from("B")];
let first: &String = workers.iter().next().unwrap();
assert_eq!(first, "A");
let names: Vec<String> = workers.drain(..).collect();
assert_eq!(names, ["A", "B"]);
assert!(workers.is_empty());
```

<a id="tasks"></a><a id="p06-tasks"></a>

### 1. 闭包创建时带走了哪些数据？

先看 `main` 准备的三样东西。`env::args_os().skip(1)` 跳过程序名，之后每次 `next()` 得到 `Option<OsString>`。元组模式 `(Some(size), Some(query))` 要求前两个参数都存在。`let … else` 的失败分支直接返回用法错误。

| 表达式 | 结果类型 | 具体发生了什么 |
|---|---|---|
| `size.to_str()` | `Option<&str>` | 尝试把系统字符串借成 UTF-8 文本 |
| `.ok_or_else(usage)?` | `&str` | `None` 时才调用 `usage()` 构造错误，`?` 从 `main` 返回该错误 |
| `.parse::<usize>()` | `Result<usize, ParseIntError>` | 尝试得到无符号整数。零也能解析，是否允许零由线程池判断 |
| `.map_err(\|_\| usage())?` | `usize` | `Result::map_err` 只改失败值。忽略底层解析错误，对外统一显示用法 |
| `Arc::from(query.to_str().ok_or_else(usage)?)` | `Arc<str>` | 按左侧类型创建一份共享的查询文本 |
| `args.map(PathBuf::from)` | 一个 `Item = PathBuf` 的迭代器 | `Iterator::map` 惰性地把剩余的系统字符串转成拥有路径的值 |
| `.collect()` | `Vec<PathBuf>` | 消费上面的迭代器。这里确定至少有一个文件，再创建工作线程 |

注意表里有两个不同的 `map` 家族。`map_err` 的接收者只含一次解析的成败，闭包最多调用一次。`args` 是迭代器，传进去的 `PathBuf::from` 是函数项，`collect` 遍历几条路径就调用几次。`usage` 不带括号时也能作为值传递。

进入 `for path in paths`。这里按值消费向量，每轮取出一个 `PathBuf`。接着执行 `let query = Arc::clone(&query);`。右侧的 `query` 来自循环外，左侧是本轮的新绑定。`Arc` 用原子引用计数允许多个所有者共享同一份数据。把命令行的 `&str` 转成 `Arc<str>` 时复制一次内容，之后每次克隆只增加强引用计数。最外层的句柄仍可供下一轮使用。

再读 `pool.submit(move || { … })`。竖线之间是空的参数表。调用 `submit` 时创建闭包并交出它，之后某个 `worker` 才会执行闭包体。工作线程有可能在 `submit` 返回前就开始运行。这个闭包需要保存的环境可以想象成含有 `path: PathBuf` 和 `query: Arc<str>` 的结构体。

- 调用 `search(&path, &query)` 时，参数位置的解引用强制转换把 `&PathBuf`、`&Arc<str>` 变成 `&Path`、`&str`。两个借用只用于这次查询。
- `fs::read_to_string` 在工作线程中产生 `text: String`。`text.lines().enumerate()` 在 `for` 的驱动下逐项给出 `(usize, &str)`。先编号再筛选，所以日志的第二、四行不会变成命中列表的第一、二行。
- `line: &str` 指向 `text` 的一部分。`search` 返回时释放 `text`，主线程却可能很久以后才来取结果。于是只对命中的 `line` 调用 `to_owned()`，把它复制为 `String`。若只要行号，可以直接保存 `index + 1`，省去这些字符串复制。
- `Report { path, hits }` 是同名字段简写。`path` 的借用已经结束，现在整条路径移入报告。`hits: io::Result<Vec<Hit>>` 包含结果或错误。即使打开文件就失败，主线程照样能知道是哪条路径出了问题。

对照 02 · minigrep 的 [`find_loop`][p02-borrow]。那里由调用者保留原文，所以可以返回 `Vec<&'text str>`。在本例中，决定要复制命中行的关键是**读者拿到报告时，文件缓冲区已经释放**。即使只开一条工作线程，这个所有权关系也不变。

**回看**　[04 · 下次清空缓冲区前怎样保存一行][p04-buffer]

**接着读**　[07 · 克隆客户端时如何复用连接池][p07-client] · [10 · 为什么子节点只弱引用父节点][p10-owners]

<a id="capture"></a>

### 2. `move` 和 `FnOnce` 回答两个问题

**创建闭包时，环境从哪里来？** 没写 `move` 时，编译器根据闭包体怎样使用外部变量推断捕获方式。常见情形有共享借用、可变借用、按值取走。写了 `move` 就按值捕获用到的部分。`Copy` 类型的值会复制，`String` 等类型的值会移动。只有先显式克隆 `Arc`，循环外的那个句柄才能保留下来。

**调用闭包时，环境还剩下什么？** 下面三个辅助函数通过参数约束说明各自需要什么能力。三个闭包都写了 `move`，却分别适合不同的调用方式。

```rust
fn read_twice(f: impl Fn() -> usize) -> (usize, usize) {
    (f(), f())
}

fn update_twice(mut f: impl FnMut() -> usize) -> (usize, usize) {
    (f(), f())
}

fn take_once(f: impl FnOnce() -> String) -> String {
    f()
}

let query = String::from("error");
assert_eq!(read_twice(move || query.len()), (5, 5));

let mut count = 0;
let next = move || {
    count += 1;
    count
};
assert_eq!(update_twice(next), (1, 2));
assert_eq!(count, 0); // 整数实现 Copy，闭包里改的是捕获时得到的那一份。

let path = String::from("api.txt");
assert_eq!(take_once(move || path), "api.txt");
```

| 对调用者的承诺 | 调用时只需要什么 | 为什么示例满足它 |
|---|---|---|
| `Fn() -> usize` | 对闭包的共享借用 `&self` | `len()` 借用闭包拥有的字符串。第一次调用后字符串仍在 |
| `FnMut() -> usize` | 对闭包的可变借用 `&mut self` | 计数值原地增加。辅助函数用 `mut f` 使它可以多次被可变借用 |
| `FnOnce() -> String` | 可以按值消耗闭包 `self` | 最后一个闭包把整个路径交给调用者。再调用就没有原来的路径可交了 |

在参数和返回类型相同的前提下，满足 `Fn` 就满足 `FnMut`，满足 `FnMut` 就满足 `FnOnce`。因此 `submit` 只要求 `FnOnce`，以上三种任务都能接收。这个约束让调用者可以消耗一次闭包，没有承诺一定会调用它。`pargrep` 的搜索闭包会把 `path` 移入报告，只具备这里的第三种能力。去掉 `move` 也改变不了取走 `path` 这件事。

下面的反例中，`task` 在调用时把路径移交给了 `first`。编译器会拒绝第二次调用。

```compile_fail,E0382
let path = String::from("api.txt");
let task = move || path;
let first = task();
let second = task();
```

**回看**　[02 · 修改计数器的闭包为什么仍能过滤][p02-fn-traits] · [05 · 没有参数的闭包怎样读到 `self`][p05-capture-self]

**接着读**　[07 · `async move` 怎样把环境交给任务][p07-tasks] · [16 · 捕获环境的闭包为何不能转成 `fn`][p16-fn-pointer]

<a id="static"></a>

### 3. 局部创建的 `String` 为什么能满足 `'static`？

先把线程池拆成一次 [`thread::spawn`](https://doc.rust-lang.org/std/thread/fn.spawn.html)。普通线程可以在创建它的函数返回后继续运行。它接收的闭包和闭包的返回类型都要满足 `Send + 'static`。`Send` 允许一个值的所有权跨线程转交。`'static` 在这里用来排除依赖短期借用的类型。

```rust
let query = String::from("error");
let task = std::thread::spawn(move || query.len());
let size = task.join().expect("线程异常退出");
assert_eq!(size, 5);
```

`task: JoinHandle<usize>` 代表这条线程，`join()` 消耗句柄并等待它退出。`String` 自己拥有字节，闭包拥有这个 `String`。线程结束时就能释放它，主线程只收到 `usize`。

只改动闭包捕获的值，情况就变了。下面标注为 `compile_fail` 的反例预期编译失败。

```compile_fail,E0597
let query = String::from("error");
let borrowed = query.as_str();
let task = std::thread::spawn(move || borrowed.len());
let size = task.join().unwrap();
```

`borrowed: &str` 只借用了局部变量 `query`。把引用按值捕获，复制到闭包里的仍是这个引用。即使下一行马上 `join`，也无法消除 `spawn` 函数签名对闭包类型的要求。`'a` 这样的生命周期标注能描述借用关系，不能让局部变量多活一段时间。

如果线程只需在一个已知的范围里工作，可以把退出保证写进接口。[`thread::scope`](https://doc.rust-lang.org/std/thread/fn.scope.html) 会在返回前等待作用域内还未手动回收的线程，因此允许它们借用作用域外、能一直存活到范围结束的值。

```rust
let query = String::from("error");
let size = std::thread::scope(|scope| {
    let task = scope.spawn(|| query.len());
    task.join().unwrap()
});
assert_eq!(size, 5);
assert_eq!(query, "error");
```

最后区分三处看起来很像的写法。

| 写法 | 管的是什么 | 放回这个例子 |
|---|---|---|
| `&'static str` | 引用中的生命周期 | 字符串字面量 `"error"` 的内容在整个程序期间都有效。存放这个引用的局部变量可以提前离开作用域 |
| `T: 'static` | 对泛型实参的约束 | `String` 和 `Arc<str>` 都能满足。`Arc<&'a str>` 如果只包着短期借用，复制引用计数句柄也无济于事 |
| `static NAME: T = …;` | 一个拥有静态存储期的项 | 例如 `static DEFAULT_QUERY: &str = "error";`。这里第一个 `static` 是声明的关键字。程序实际从命令行读取查询词 |

`Send` 和 `'static` 互相推不出来。`Rc<String>` 可以拥有完整的字符串，却使用非原子引用计数，不能把这个 `Rc` 送到另一条线程。局部字符串的 `&str` 可以满足 `Send`，却过不了上例的 `'static` 检查。

**对照阅读**　[02 · 查询词先释放，哪些值还能用][p02-scope] · [07 · `async move` 怎样把环境交给任务][p07-tasks]

<a id="job"></a>

### 4. 从泛型 `F` 和 `T` 到同一种 `Job`

回到 `pool.rs` 的 `submit<F, T>`。它接收任务，返回将来可以取结果的接收端。把约束读成两次方向相反的转交。

| 类型 | 本次调用代入的具体类型 | 经哪条通道传递 |
|---|---|---|
| `F: FnOnce() -> T + Send + 'static` | `main` 中捕获路径和查询词的匿名闭包类型 | 被包装在 `Job` 里，主线程交给工作线程 |
| `T: Send + 'static` | `Report` | 从工作线程交还主线程 |
| `io::Result<mpsc::Receiver<T>>` | `io::Result<mpsc::Receiver<Report>>` | `submit` 的直接返回值。`Ok` 说明已入队，文件能否读取还要看报告 |

为什么不直接创建 `channel::<F>()`？每个闭包表达式都有自己的匿名类型。即使两个表达式都写成 `|| 1`，匿名类型也不同。一个 `ThreadPool` 先创建，随后可以多次调用 `submit`，不同调用可以传入不同的 `F` 和 `T`。队列需要一个能事先确定的元素类型。

`submit` 把具体任务再包一层。外层闭包捕获 `task: F` 和 `reply: Sender<T>`。工作线程调用这层闭包时，先运行 `let value = task();`，再用 `reply.send(value)` 把 `T` 发到本次提交专用的通道。`let _ = …;` 有意丢弃发送结果。主线程若因输出失败已放弃接收，任务也无需为此让整个工作线程退出。最后一条语句以分号结束，外层闭包返回 `()`。

现在可以逐层读 `type Job = Box<dyn FnOnce() + Send + 'static>;`。

| 部分 | 在队列里起什么作用 |
|---|---|
| `type Job = …` | 类型别名。`Job` 和右侧写法代表同一种类型 |
| `FnOnce()` | 无参数，省略 `-> ()`。工作线程从队列取到任务后，可以调用一次并消耗它 |
| `Send + 'static` | `+` 表示同时满足多项约束。这个对象能跨线程移交，并且不依赖短期借用 |
| `dyn` | 把具体闭包类型隐藏在 trait 对象后。调用时通过虚函数表找到实际实现，属于动态分发 |
| `Box<…>` | 队列需要按值存放统一大小的元素。`Box` 让它拥有指向对象的指针，连同动态调用所需的元数据一起移动。这里的非空捕获环境存放在堆上 |

泛型和动态分发各用了一次。调用处知道传给 `submit` 的 `F` 与 `T`，编译器可以针对具体类型生成代码。到了 `worker`，它只知道 `Job`，读文件的细节都藏在这次 `job()` 调用后面。代价包括装箱分配、间接调用和每个任务自己的结果通道。如果程序永远只处理同一种搜索任务，队列也可以直接传递一个含路径、查询词和回复端的结构体，把搜索逻辑写进工作线程。

**对照阅读**　[05 · 多种错误怎样转成同一个返回类型][p05-output] · [21 · 哪些任务可以跨工作线程调度][p21-future]

<a id="queue"></a>

### 5. 为什么接收端外面有两层包装？

`ThreadPool::new` 用标准库的 `mpsc::channel()` 创建任务队列。`mpsc` 表示多生产者、单消费者。可以克隆 `Sender` 产生多个发送端，本项目有意只保留一个。与 Go 中常见的多条 goroutine 直接从同一通道读取的写法不同，这里的 `Receiver` 没有实现 `Sync`，多条线程无法直接共享对它的引用。

| 从内到外 | 能做什么 |
|---|---|
| `mpsc::Receiver<Job>` | 有唯一的接收端。`recv()` 返回 `Result<Job, RecvError>`，暂时没有消息且仍有发送端时会阻塞 |
| `Mutex<Receiver<Job>>` | 让多条线程轮流独占接收端。锁内的数据可以跨线程移交，就能借助这把锁安全地轮流访问 |
| `Arc<Mutex<Receiver<Job>>>` | 每条工作线程获得一个共同拥有这把锁的句柄。`main` 创建池时的局部变量离开作用域，队列仍然存在 |

`T: Sync` 表示 `&T` 可以安全地跨线程传递。`Arc` 用原子操作保护引用计数，内部数据是否能在多条线程间安全共享仍取决于它自己的类型。本项目里的 `str` 可供并发读取，所以查询词只要 `Arc<str>` 就够了。任务队列还需要 `Mutex` 协调接收。

现在逐步执行 `worker`。下面是其中取任务的一小段，`queue` 来自外层函数参数。

```text
let next = {
    let Ok(receiver) = queue.lock() else {
        return;
    };
    receiver.recv()
};
```

1. `lock()` 可能阻塞，直到当前线程拿到锁。成功时 `receiver` 的实际类型是 `MutexGuard<'_, Receiver<Job>>`。`'_` 表示让编译器根据借用推断生命周期。若锁已中毒，本线程退出。
2. 守卫通过解引用提供对接收端的访问。`receiver.recv()` 在锁内等待一项工作。空闲时可能有一条线程等消息，其余线程等锁。
3. `recv()` 末尾没有分号，整个块的值交给 `next`。成功时里面装的是拥有任务的 `Box`，它没有借用守卫。出了右花括号，守卫析构并释放锁。
4. `let Ok(job) = next else { return; };` 在队列关闭且已空时终止循环。成功时执行 `job()`，其他线程已经可以取任务了。

注意下面这个看起来简洁的改法。它改变了临时守卫的作用域，`unwrap` 也把锁中毒的处理改成了 panic。

```text
while let Ok(job) = queue.lock().unwrap().recv() {
    job();
}
```

匹配成功后，条件表达式里创建的临时守卫会一直保留到本次循环体结束。于是第一个线程执行整个 `job()` 期间，第二个线程连任务也取不到。把守卫绑定在单独的块内，是为了精确表达解锁时机。

`pool.rs` 的测试用两条线程复现这个差别。第一项任务先发出“已经开始”的信号，然后等测试放行。测试在放行前要求第二项和第三项返回线程 ID。正确实现中，另一个工作线程连续接下这两项工作。若执行任务时仍持锁，第二项就无法返回。测试用通道安排先后，超时只负责让死锁表现为测试失败。

**接着读**　[17 · 共享队列和传递元素分别要求什么][p17-send] · [17 · 条件变量返回后还要重查状态][p17-wait]

<a id="order"></a><a id="p06-order"></a>

### 6. 怎么让第二份报告先到、第一份报告先写？

`main` 的 `replies` 推断为 `Vec<Receiver<Report>>`。两个文件对应两个独立的结果通道，按输入路径的先后把接收端压入向量。工作线程从同一个任务队列取工作，却从各自任务携带的 `reply` 发回结果。

| 一个可能的执行顺序 | 主线程 | `api.txt` 的任务 | `db.txt` 的任务 |
|---|---|---|---|
| 提交结束 | 保留两个接收端 | 在读文件 | 在读文件 |
| 第二项先完成 | 在第一个 `recv()` 等待 | 仍在读取 | 报告已送入第二条通道，工作线程可以继续领任务 |
| 第一项也完成 | 输出 `api.txt` 第 2、4 行 | 报告已送入第一条通道 | 报告仍在等主线程读取 |
| 进入下一轮 | 取出第二份报告，输出 `db.txt` 第 1 行 | 已完成 | 已完成 |

**提交多少任务之后才等第一份结果？** 设有两条工作线程，要搜索 A、B、C 三份文件，其中 A 最慢。只改变主线程提交和等待的顺序，就能看到三种行为。

| 主线程怎样安排 | A 仍在搜索时，另一条线程能做什么 |
|---|---|
| 提交 A，立即 `recv` 等 A，再提交 B | B、C 都还没交给线程池，只能等。这样就逐个搜索了 |
| 先提交 A、B、C，再按输入顺序接收（本例） | 可以搜索 B，发回结果后继续搜索 C |
| 先提交 A、B，任一项完成就回收它，再补一个任务 | 若先收到 B，就能提交 C，最多保留两个尚未回收的任务 |

[线程池测试](https://github.com/jichen2002/rust-by-reading/blob/master/projects/06-pargrep/src/pool.rs) 用通道让第一项停在 `gate.recv()`。主线程收到第二项的结果后才提交第三项，直到第三项也返回才放行第一项。这个顺序证明，即使没有一次提交全部工作，也能让任务重叠执行。测试预先知道该等第二项。面对完成顺序未知的文件，可以用共享的完成通道携带序号，或对照 [07 如何回收任意完成的任务再补位][p07-limit]。

**什么时候输出？** 本例的 `write_reports` 按输入顺序等待。标准库的 `channel` 是无界通道，`send` 无须等对方执行 `recv`。如果 A 特别慢，先完成的 B、C 就要占用内存等它。即使采用第三种策略，提前收回的报告也得按序号暂存，限制在途任务数并不能单独限制这部分内存。

再看一条坏路径。`reply.recv()` 的结果包含两层成败，分别需要不同的控制流。

| 实际情况 | 表达式的结果 | 接下来做什么 |
|---|---|---|
| 文件正常 | `Ok(Report { path, hits: Ok(lines) })` | 逐个拆开 `Hit`，向标准输出写入行。向量可以为空 |
| 文件不存在或内容无法解码 | `Ok(Report { path, hits: Err(error) })` | 把路径和原因写到标准错误，记下最终失败状态，继续读下一份报告 |
| 工作线程未送出报告就退出 | `Err(RecvError)` | `map_err` 改成 IO 错误，`?` 提前离开 `write_reports` |

`?` 的作用只到当前函数为止。`search` 中的 `fs::read_to_string(path)?` 可以提前结束这一次搜索。回到闭包，`let hits = search(…);` 没有加 `?`，拿到的整个 `Result` 都能放进报告。如果主线程对 `hits` 再用一次 `?`，就会让第一个坏文件打断所有输出。这里选择 `match` 正是为了保留后续文件的结果。

命令行入口返回 `io::Result<ExitCode>`。`Ok(ExitCode::FAILURE)` 表示所有报告都已处理完，其中有文件失败。写入失败等外层 `Err` 则交给运行时报告。前面已经写出的内容不会撤回。

<a id="shutdown"></a><a id="p06-shutdown"></a>

### 7. 最后一个任务结束后，谁叫醒工作线程？

最后一个文件处理完，工作线程又回到了 `recv()`。它无法自己判断下一条任务还会不会来。`pool` 离开作用域时，Rust 调用 `impl Drop for ThreadPool` 中的 `drop(&mut self)`，按下面的顺序关闭。

1. **先取走发送端。** 只有 `&mut self` 时，不能直接把字段移走，给原结构体留下未初始化的位置。字段用 `Option<Sender<Job>>` 包一层，`self.sender.take()` 取出原来的 `Some(sender)`，留下 `None`。`std::mem::drop` 是可直接使用的普通函数，接收取出的值并立即释放它。
2. **把队列里已有的任务做完。** 此时已没有任何任务发送端。工作线程仍能收到此前入队的消息，队列耗尽后 `recv()` 返回 `Err`，等待中的线程也能依次退出。若遗漏一个发送端副本，队列即使空了也可能继续等待。
3. **再等工作线程。** `self.workers.drain(..)` 移出整个范围的句柄，`join(self)` 逐个消耗句柄并等待线程结束。只丢弃 `JoinHandle` 会让线程脱离等待。若先 `join` 再关发送端，主线程等工作线程退出，工作线程等主线程关闭队列，两边都无法前进。

`thread::Builder::spawn` 创建线程失败时会返回错误。`ThreadPool::new` 先构造 `pool`，每成功启动一条线程就把句柄放进去。因此即使创建到一半就被 `?` 打断，已创建的线程也会由同一个析构流程回收。

这套关闭方式有边界。输出失败时已提交的工作仍会继续，若某次读取一直不结束，`join` 也会一直等待。线程因为 panic 退出时，析构函数会忽略这次 `join` 的错误，继续等待其余线程。这个小型线程池没有补充工作线程或重试任务的机制。普通文件 IO 错误通过 `Result` 传递，不需要靠 panic 退出。

**接着读**　[17 · 输入出错时先关闭队列再返回][p17-close]

<a id="gate"></a>

### 两条测试通道分别证明什么？

[线程池单测](https://github.com/jichen2002/rust-by-reading/blob/master/projects/06-pargrep/src/pool.rs) 里的 `started.send(thread::current().id())` 把当前线程的 `ThreadId` 发给测试端。收到它之后，测试知道第一项已经开始，还没有放行。另一条通道传的是 `()`，因为 `release.send(())` 只需要让 `gate.recv()` 能返回，无须携带业务数据。`recv_timeout` 为异常等待设置上限，正常路径依靠消息决定先后。最后一项测试在 `drop(pool)` 返回后使用 `try_recv`，要求结果此时已经就绪。若改用阻塞的 `recv`，即使析构没有等线程做完，测试也可能因为额外等待而通过。

**接着读**　[08 · 提交成功还要再等一次回信][p08-reply]

### 核对依据

- [Rust Reference · 闭包的捕获与调用 trait](https://doc.rust-lang.org/reference/types/closure.html#call-traits-and-coercions) · [trait 对象与动态分发](https://doc.rust-lang.org/reference/types/trait-object.html)
- [Rust by Example · 两种 `'static` 用法](https://doc.rust-lang.org/rust-by-example/scope/lifetime/static_lifetime.html) · [Rust Reference · 静态项](https://doc.rust-lang.org/reference/items/static-items.html)
- [`Arc` 的线程安全条件](https://doc.rust-lang.org/std/sync/struct.Arc.html#thread-safety) · [`MutexGuard`](https://doc.rust-lang.org/std/sync/struct.MutexGuard.html) · [Rust Book · 线程池与锁的作用域](https://doc.rust-lang.org/book/ch21-02-multithreaded.html)
- [`mpsc::channel`](https://doc.rust-lang.org/std/sync/mpsc/fn.channel.html) · [`Receiver::recv`](https://doc.rust-lang.org/std/sync/mpsc/struct.Receiver.html#method.recv) · [Rust Book · 关闭线程池](https://doc.rust-lang.org/book/ch21-03-graceful-shutdown-and-cleanup.html)

[lookup]: ../../READING.md#lookup
[p02-borrow]: ../02-minigrep/GUIDE.md#borrow
[p02-fn-traits]: ../02-minigrep/GUIDE.md#fn-traits
[p02-scope]: ../02-minigrep/GUIDE.md#scope
[p04-args]: ../04-tail/GUIDE.md#args
[p04-buffer]: ../04-tail/GUIDE.md#buffer
[p05-capture-self]: ../05-slowlog/GUIDE.md#capture-self
[p05-output]: ../05-slowlog/GUIDE.md#output
[p07-client]: ../07-httpcheck/GUIDE.md#client
[p07-limit]: ../07-httpcheck/GUIDE.md#limit
[p07-tasks]: ../07-httpcheck/GUIDE.md#tasks
[p08-reply]: ../08-kvserve/GUIDE.md#reply
[p10-owners]: ../10-treefs/GUIDE.md#owners
[p16-fn-pointer]: ../16-object-pool/GUIDE.md#fn-pointer
[p17-close]: ../17-bounded-queue/GUIDE.md#close
[p17-send]: ../17-bounded-queue/GUIDE.md#send
[p17-wait]: ../17-bounded-queue/GUIDE.md#wait
[p21-future]: ../21-mini-runtime/GUIDE.md#future
[r-closures]: ../../READING.md#r-closures
[r-limits]: ../../READING.md#r-limits
[r-tasks]: ../../READING.md#r-tasks
[r-threads]: ../../READING.md#r-threads
[r-values]: ../../READING.md#r-values
