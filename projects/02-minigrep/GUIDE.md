## 沿着一条 ERROR 读三遍

**相关路线**　[借用与所有权][r-values] · [生命周期][r-lifetime] · [惰性迭代][r-iter] · [闭包捕获][r-closures] · [测试与边界][r-tests] · [符号与库速查][lookup]

打开 [三个搜索函数](https://github.com/jichen2002/rust-by-reading/blob/master/projects/02-minigrep/src/lib.rs)，先看它们的返回类型。输入是同一份四行日志，命中第 2、4 行。现在只关心一个问题，**想把第 2 行交给调用者，必须把第 4 行也找出来吗？**

<a id="borrow"></a><a id="p02-borrow"></a>

## 1　循环结束后，向量里的字符在哪里？

读 `find_loop<'text>(text: &'text str, query: &str) -> Vec<&'text str>` 时，先遮住所有 `'text`。函数借两段字符串，交回一个装有字符串切片引用的动态数组。`Vec::new()` 创建空向量，`mut` 允许 `push` 修改它。`for` 逐个取出 `text.lines()` 给出的 `&str`，`if` 仅在 `contains` 返回 `true` 时执行块内的语句。

| 浏览到的行 | 判断 | 此刻 `hits` 中的元素分别指向原文的哪里 |
|---|---|---|
| INFO ready | 假 | 空 |
| ERROR 登录超时 | 真 | 第 2 行 |
| WARN retry | 假 | 第 2 行 |
| ERROR storage full | 真 | 第 2 行、第 4 行 |

`main` 里的 `String` 拥有一整段连续的 UTF-8 字节。第一个命中从字节偏移 11 开始，长度为 18 字节，换行符不在其中。一个 `&str` 就能描述这段位置和长度。`hits.push(line)` 保存的是这一份描述，两个元素指向**同一份原文的不同区间**。向量扩容可能重新分配存放这些引用的空间，无须复制各行字符。即使两行内容相等，位置也可以不同。

现在把标注放回来。`'text` 是一个生命周期参数，常见的 `'a` 只是换了个短名字。`fn find_loop<'text>` 声明名字，`&'text str` 把输入的借用与它关联，`Vec<&'text str>` 承诺结果中的每个引用在这段借用期间有效。调用者要继续使用结果，就要让原文在相应期间保持有效。标注不会让 `String` 多活一秒，也没有运行时计时器。

为什么不能把标注都省去？普通函数每个省略的输入引用各有独立生命周期。若只有一份输入借用，省略的输出引用通常就跟它关联。这里有两份，编译器不能从签名选出一份，也不会根据函数体猜接口。下面的反例即使函数体完全没用到查询词，仍会遇到 E0106。

```compile_fail,E0106
fn first(text: &str, _query: &str) -> Option<&str> {
    text.lines().next()
}
```

给 `text` 和返回值标上 `'text` 就表达了所需关系。`query: &str` 的生命周期仍单独省略。`hits` 这个向量可以按值移出函数，因为它拥有自己的容器。若在原文销毁后再用其中的引用，则会触发库文档中的 E0597。回看 [01 的借用][p01-borrow]，那里返回的三个数字都独立于输入。

**接着读**　[04 · 下次清空缓冲区前怎样保存一行][p04-buffer] · [06 · 共享查询词，匹配行随报告返回][p06-tasks]

<a id="last-use"></a>

### 向量还在作用域内，可以先释放原文吗？

看 [`find_loop` 的两段文档测试](https://github.com/jichen2002/rust-by-reading/blob/master/projects/02-minigrep/src/lib.rs)。先用 `String::from` 创建原文，再让 `hits: Vec<&str>` 保存命中行。标准库函数 `drop(text)` 按值接收 `String`，因此这一步要移走并销毁原文。

| 后两步的顺序 | 编译器为什么接受或拒绝 |
|---|---|
| 读 `hits.len()`，再 `drop(text)` | 后面不再使用结果或从中取出的切片，借用可以在释放前结束 |
| 先 `drop(text)`，再读 `hits.len()` | 即使只问长度，仍需使用这个含借用的向量。移走 `text` 时会报 E0505 |

`hits` 的名字在两个版本中都一直可见到块尾。编译器根据控制流判断这次借用需要有效到哪里，这叫**非词法生命周期**（NLL）。在第一种顺序下，向量本身仍在块尾析构，它释放保存引用的空间，不需要再读取原文。若先取出一个行切片，后面还要用它，借用就必须覆盖那次使用。也不要把借用结束理解为所有局部变量都会在最后一次使用后立即析构。

**借用何时结束**　[07 · 读完请求后怎样重新借用同一条连接][p07-local-io] · [11 · 按值遍历数组后何时还能用它][p11-array-copy] · [19 · 字段借用结束后才能清空槽位][p19-slot]

**值由谁保管**　[08 · 让日志目录活过三次服务启动][p08-restart-test] · [15 · 借用结束后，谁还负责数组里的值][p15-invariant] · [16 · 对象被取走后，池为什么还要活着][p16-lifetime]

<a id="filter"></a>

## 2　从控制流读到函数式组合

`find_iter` 把“遍历、判断、保存”拆给三个标准库操作。读点号链时，先记下左边产生什么，再看右边需要什么。

| 表达式 | 得到的值 | 此时检查了几行 |
|---|---|---|
| `text.lines()` | `std::str::Lines<'text>`，每项 `&'text str` | 0 |
| `.filter(\|line\| line.contains(query))` | `Filter<Lines<'text>, P>`，这里用 `P` 代指闭包的具体类型 | 0 |
| `.collect()` | `Vec<&'text str>`，由函数声明的返回类型推断 | 4 |

`Iterator` 是标准库的 trait，可以把它理解为一组迭代器共同遵守的接口。这里的 `Self` 代表当前迭代器类型，`Self::Item` 是它规定的单个元素类型。`filter` 对谓词的要求是 `P: FnMut(&Self::Item) -> bool`。把 `Self::Item` 替换成 `&'text str`，就得到 `&&'text str`。外层借用只在检查这一个候选项时需要。谓词点头以后，`filter` 交出原来的项，所以向量里仍然是 `&str`。

为什么要多借一层？`filter` 也能处理 `String` 这样按值交出的元素。若判断时就把元素送给闭包，判断完就不能再把同一项交给下游了。这里可以显式写成 `|line: &&str| (*line).contains(query)`。源码里方法调用会自动解引用。也可以用参数模式 `|&line|`，匹配掉外层引用并复制内部的共享引用。

闭包有两条获得数据的途径。`line` 在竖线之间，每检查一项就由 `filter` 重新传入。`query` 写在闭包体里，来自外层函数的局部绑定。闭包可以捕获它，普通的嵌套 `fn` 没有这种隐式环境。这里闭包只读查询词，借用局部绑定就够了。`collect` 在函数返回前完成全部调用，因此借用不会逃出函数。

**接着读**　[05 · 没有参数的闭包怎样读到 `self`][p05-capture-self] · [05 · 筛选路由，按耗时取最大值][p05-query]

<a id="lazy"></a><a id="p02-lazy"></a>

## 3　把消费点挪到调用者手里

`find_lazy` 沿用同一条 `filter` 链，去掉 `collect`。现在把迭代器交给调用者，函数栈上的局部绑定已经离开作用域。试着把原来那个借用局部绑定的闭包原样返回，编译器会指出它可能活得比 `query` 这个形参更久。

```compile_fail,E0373
fn deferred<'t, 'q>(text: &'t str, query: &'q str)
    -> impl Iterator<Item = &'t str> + use<'t, 'q>
{
    text.lines().filter(|line| line.contains(query))
}
```

源码多了一个 `move`。可以把迭代器想成带有两份状态的值，第一份是还没走完的 `Lines`，第二份是含有查询词引用的闭包。`move` 令闭包按值捕获 `query`。这里的值是 `&str`，实现了 `Copy`，复制引用即可。持有字符的 `String` 仍在调用者那里。换成捕获拥有字符的 `String`，按值捕获就会转移所有权。

**接着读**　[11 · `take` 在读到坏行前停止][p11-lazy]

<a id="fn-traits"></a>

**捕获方式和调用方式分开判断。** `move` 描述构造闭包时怎样取得环境。`Fn`、`FnMut`、`FnOnce` 描述调用时怎样使用环境。只读查询词的闭包能通过共享借用调用，满足 `Fn`，自然也能交给要求 `FnMut` 的 `filter`。若要顺便计数，下面的闭包每次都会修改环境，仍然符合 `FnMut`。

```rust
let text = "INFO ready\nERROR 登录超时\nWARN retry\nERROR storage full";
let mut inspected = 0;
let first = {
    let mut hits = text.lines().filter(|line| {
        inspected += 1;
        line.contains("ERROR")
    });
    hits.next()
}; // 迭代器离开作用域，闭包对 inspected 的可变借用也结束了。
assert_eq!(first, Some("ERROR 登录超时"));
assert_eq!(inspected, 2);
```

`next(&mut self)` 要更新进度，需要可变地借用迭代器。`Option` 用 `Some(行)` 或 `None` 表示这次取到了什么。若保留同一个迭代器并继续取值，过程如下。

| 调用 | 本次检查 | 返回值 |
|---|---|---|
| 构造 `find_lazy` | 无 | 可继续搜索的迭代器 |
| 第一次 `next()` | 第 1、2 行 | `Some("ERROR 登录超时")` |
| 第二次 `next()` | 第 3、4 行 | `Some("ERROR storage full")` |
| 第三次 `next()` | 已到末尾 | `None` |

三种版本都用到了迭代器。`loop` 让 `for` 在函数内驱动它，`iter` 让 `collect` 在函数内驱动它，`lazy` 让调用者决定驱动多少次。若输出所有命中行，三者都要查完整份输入。前两种额外保存与命中数成比例的引用，最后一种只需保存遍历状态。命令行读入整份文件的成本三者相同。

**回看**　[01 · 调用 `count` 后原文为什么仍可用][p01-iter]

**接着读**　[04 · 遍历窗口时借用、修改或取走元素][p04-iter] · [06 · 按值捕获也可能实现 `Fn`][p06-capture]

<a id="scope"></a>

## 4　把 next 移过右花括号

逐段读 `-> impl Iterator<Item = &'text str> + use<'text, 'query>`。

- `impl Iterator` 由函数选择一种具体迭代器类型，调用者按迭代器接口使用它。这里隐藏了很难直接写出名字的闭包类型。
- `Item = &'text str` 约束**已经取出的行**。这一行只指向原文。
- `use<'text, 'query>` 列出隐藏类型可以捕获的泛型参数。这里的迭代器保存了两份借用。Rust 2024 在此处默认就允许捕获两者，显式写出便于和 `Item` 对照。这个 `use` 控制类型能提到哪些参数，闭包的 `move` 控制实际值如何进入闭包。

在 [库的文档测试](https://github.com/jichen2002/rust-by-reading/blob/master/projects/02-minigrep/src/lib.rs) 中，`text` 在外层创建，`query = String::from("ERROR")` 在内层创建。只移动一次调用的位置，就会改变跨过右花括号的值。

| 内层块的尾表达式 | 带到外层的值 | 查询词释放后 |
|---|---|---|
| `find_iter(&text, &query)` | 向量 | 可以访问所有已找到的行 |
| `find_lazy(&text, &query).next()` | `Option<&str>` | 可以访问刚取出的行 |
| `find_lazy(&text, &query)` | 仍需查询词的迭代器 | 在外层调用 `next` 编译失败 |

这里特意让查询词由局部 `String` 拥有。若直接传字符串字面量 `"ERROR"`，它的类型是 `&'static str`，字节在整个程序运行期间有效，局部变量退出时就观察不到相同的限制。

两个输入都标 `'a`，返回 `impl Iterator<Item = &'a str> + 'a` 也能写出搜索。调用时可以选一段两份借用都有效的共同区间，原始对象不必同时销毁。`+ 'a` 要求返回类型满足这个存活约束。代价是 `Item` 也用了同一个 `'a`，于是连已经取出的行也受短查询词限制。下面这份实现本身合法，最后一行使用结果时却暴露了过强的限制。

```compile_fail,E0597
fn together<'a>(text: &'a str, query: &'a str) -> impl Iterator<Item = &'a str> + 'a {
    text.lines().filter(move |line| line.contains(query))
}
let text = String::from("ERROR 登录超时");
let first = {
    let query = String::from("ERROR");
    together(&text, &query).next()
};
assert_eq!(first, Some("ERROR 登录超时"));
```

**接着读**　[06 · 区分拥有字符串和持有短借用][p06-static]

<a id="cli"></a><a id="p02-cli"></a>

## 5　三条路径共用一个出口

Cargo 把同一包里的 `src/lib.rs` 和 `src/main.rs` 分别编译成库 crate 和二进制 crate。命令通过库名 `minigrep` 使用公开的搜索函数，因此库里的函数要写 `pub` 才能从这里调用。

回到 [main.rs](https://github.com/jichen2002/rust-by-reading/blob/master/projects/02-minigrep/src/main.rs)。`args_os` 逐个交出 `OsString`。`skip(1)` 跳过程序名，每次 `next()` 得到 `Option<OsString>`。`let (Some(query), Some(path)) = … else { return Err(usage()); };` 同时检查两个位置。失败分支必须离开当前控制流，因此下文两个名字都已绑定。`to_str()` 从原参数借出文本，再次用 `let Some(query)` 让新名字遮蔽旧名字，原值仍然存活。

若只在参数存在时做一件事，可写 `if let Some(name) = args.next() { … }`。这里还要为缺省值挑选模式，所以采用 `match`。`Some(name) if name == "loop"` 先匹配形状再检查守卫，条件不成立就继续尝试下一臂。`_` 兜住其余非法值。

最后，每个分支都**先调用** `write_lines`，令整个 `match` 的结果统一为 `io::Result<()>`。如果先用 `match` 选出待写的对象，向量与筛选迭代器会是不同类型。`impl IntoIterator<Item = &'a str>` 在参数位置允许每次调用传入不同的具体类型。`for` 按值接收向量时逐个取走其中的引用，接收惰性迭代器时继续向前筛选。`writeln!` 失败时 `?` 退出写出函数，惰性版剩下的行也就不再检查。

读 `write_lines` 时，把 `IntoIterator` 和 `Iterator` 分开。前者负责用 `into_iter(self)` 交出一个迭代器，后者提供 `next(&mut self)`。`Vec<&str>` 可以交出按值遍历的迭代器。惰性版已经是迭代器，标准库允许它直接交出自己。两条路都满足 `Item = &'a str`。若传 `&hits`，每项就成了 `&&str`，不再符合这个约束。可对照 [04 的三种遍历][p04-iter]。

**接着读**　[03 · 同一输入怎样分别核对错误变体和退出状态][p03-cli-result] · [05 · 用模块树理解 `pub(super)` 的范围][p05-modules] · [08 · 先匹配形状，再判断附加条件][p08-match-guard] · [12 · 借用命令行参数，选择静态或动态分发][p12-dispatch]

<a id="tests"></a>

### 两个测试文件分别能看出什么？

- [cli.rs](https://github.com/jichen2002/rust-by-reading/blob/master/projects/02-minigrep/tests/cli.rs) 延续 [01 的进程测试][p01-process-test]。这次程序需要文件路径，所以用 `Sample(PathBuf)` 持有新建文件的路径。`File::create_new` 遇到已有文件会失败。构造成功后，由 `Drop` 在样本销毁时尝试删除文件，`file` 这个局部文件句柄则在 `new` 返回时已经关闭。
- [borrows.rs](https://github.com/jichen2002/rust-by-reading/blob/master/projects/02-minigrep/tests/borrows.rs) 直接调用库。对 `"命中\n跳过\n命中"`，两条结果即使都取自第一行，进程输出也一模一样。`assert_eq!` 检查文本，`std::ptr::eq` 再核对地址和切片长度，才能确认第二条确实来自末行。这里原文与切片仍同时有效，无须对裸指针做解引用。

**接着读**　[05 · 模块内测试能直接构造哪些输入][p05-testing]

核对 [借用的最后使用点](https://doc.rust-lang.org/book/ch04-02-references-and-borrowing.html)、[生命周期省略](https://doc.rust-lang.org/reference/lifetime-elision.html)、[闭包捕获与调用能力](https://doc.rust-lang.org/reference/types/closure.html)、[Iterator::filter](https://doc.rust-lang.org/std/iter/trait.Iterator.html#method.filter)、[精确捕获](https://doc.rust-lang.org/reference/types/impl-trait.html#precise-capturing) 和 [Rust 2024 的默认规则](https://doc.rust-lang.org/edition-guide/rust-2024/rpit-lifetime-capture.html)。

[lookup]: ../../READING.md#lookup
[p01-borrow]: ../01-textstat/GUIDE.md#borrow
[p01-iter]: ../01-textstat/GUIDE.md#iter
[p01-process-test]: ../01-textstat/GUIDE.md#process-test
[p03-cli-result]: ../03-spanfmt/GUIDE.md#cli-result
[p04-buffer]: ../04-tail/GUIDE.md#buffer
[p04-iter]: ../04-tail/GUIDE.md#iter
[p05-capture-self]: ../05-slowlog/GUIDE.md#capture-self
[p05-modules]: ../05-slowlog/GUIDE.md#modules
[p05-query]: ../05-slowlog/GUIDE.md#query
[p05-testing]: ../05-slowlog/GUIDE.md#testing
[p06-capture]: ../06-pargrep/GUIDE.md#capture
[p06-static]: ../06-pargrep/GUIDE.md#static
[p06-tasks]: ../06-pargrep/GUIDE.md#tasks
[p07-local-io]: ../07-httpcheck/GUIDE.md#local-io
[p08-match-guard]: ../08-kvserve/GUIDE.md#match-guard
[p08-restart-test]: ../08-kvserve/GUIDE.md#restart-test
[p11-array-copy]: ../11-iterkit/GUIDE.md#array-copy
[p11-lazy]: ../11-iterkit/GUIDE.md#lazy
[p12-dispatch]: ../12-middleware/GUIDE.md#dispatch
[p15-invariant]: ../15-mini-vec/GUIDE.md#invariant
[p16-lifetime]: ../16-object-pool/GUIDE.md#lifetime
[p19-slot]: ../19-mini-executor/GUIDE.md#slot
[r-closures]: ../../READING.md#r-closures
[r-iter]: ../../READING.md#r-iter
[r-lifetime]: ../../READING.md#r-lifetime
[r-tests]: ../../READING.md#r-tests
[r-values]: ../../READING.md#r-values
