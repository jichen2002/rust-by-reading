## 为什么第一行 404 没消耗额度

**相关路线**　[泛型与关联类型][r-types] · [静态与动态分发][r-dispatch] · [并发限制][r-limits] · [符号与库速查][lookup]

从 [lib.rs 的 stack](https://github.com/jichen2002/rust-by-reading/blob/master/projects/12-middleware/src/lib.rs) 读起。`PrefixLayer.layer(LimitLayer(2).layer(Echo))` 同时出现两个 `layer`。要理解第一行的结果，先分清创建对象和处理请求这两个时刻。

<a id="layers"></a><a id="p12-layers"></a>

### 1　从内向外组装，从外向内调用

| 时刻 | 表达式或接收者 | 手中有什么 |
|---|---|---|
| 创建内层 | `LimitLayer(2).layer(Echo)` | `Limit<Echo>` 拥有 `Echo` 和剩余额度 2 |
| 创建外层 | `PrefixLayer.layer(inner)` | `Prefix<Limit<Echo>>` 拥有完整链条 |
| 第一行 | `Prefix::call` | `"/public"` 无前缀，直接返回 `Err(Outside)` |
| 第二行 | `Prefix::call` | 从 `"/api/青山"` 借出尾部 `"青山"` |
| 第二行 | `Limit::call` | 剩余额度从 2 减到 1，将尾部交给 `Echo` |
| 返回 | `Echo::call` | 同一个切片逐层返回，`replay` 才写出 `200 青山` |

`PrefixLayer` 和 `Echo` 都是没有字段的单元结构体。`LimitLayer(2)` 是元组结构体的构造表达式，`self.0` 访问第一个字段。`layer(&self, inner: S)` 暂借构造配置，按值接收内层服务。只有包装完成的服务需要长久保存。`call(&mut self, …)` 让同一个实例能在多次请求之间更新剩余额度。

如果改成 `LimitLayer(2).layer(PrefixLayer.layer(Echo))`，首次进入额度层的就是 `/public`。调用前已扣额度，随后前缀检查失败。样本第三行便会提前得到 429。测试 `outer_layer_decides_if_a_miss_costs_quota` 给反过来组装的服务一份额度，给常规服务保留 `stack()` 默认的两份额度。[`stack` 的文档测试](https://github.com/jichen2002/rust-by-reading/blob/master/projects/12-middleware/src/lib.rs) 把两边的额度都固定成一份，同样能看到第二行一个成功，一个被拒绝。

`strip_prefix("/api/")` 产生 `Option<&str>`。`filter` 只在 `Some` 时立刻调用谓词，闭包参数 `tail` 是 `&&str`，方法调用自动解引用。`ok_or` 把 `None` 变成 `Err(Outside)`，`?` 从当前 `call` 返回。这里没有惰性迭代器，也不会为尾部再分配一份文本。

**对照阅读**　[07 · 提交前先检查在途任务数][p07-limit] · [22 · 排队算不算超时，许可何时归还][p22-order]

<a id="associated"></a>

### 2　为什么请求写在尖括号里，响应写在 trait 内部

`Service<Request>` 让请求类型参与选择实现。固定服务类型和请求类型后，一个实现再确定自己的 `type Response` 与 `type Error`。在 `Prefix<S>` 内部，`S: Service<&'a str, Error = Rejection>` 约束了内层错误，外层才可以直接转发，也可以自行拒绝。`S::Response` 是关联类型的简写，写全为 `<S as Service<&'a str>>::Response`。

独立看一次“输入由调用点选择，输出由实现确定”。下面只保留响应关联类型。

```rust
trait Measure<T> {
    type Output;
    fn measure(&self, input: T) -> Self::Output;
}
struct Bytes;
impl Measure<&str> for Bytes {
    type Output = usize;
    fn measure(&self, input: &str) -> usize { input.len() }
}
let n: <Bytes as Measure<&str>>::Output = Bytes.measure("青山");
assert_eq!(n, 6);
```

`impl<R, S> Service<R> for Limit<S>` 根本不读取请求内容，因此 `R` 也可以是数字。`Prefix<S>` 需要调用字符串方法，才把输入限定成切片。设计上参考 [Tower Service](https://docs.rs/tower-service/latest/tower_service/trait.Service.html) 与 [Layer](https://docs.rs/tower-layer/latest/tower_layer/trait.Layer.html)。Tower 还处理就绪状态并返回 Future，本例的 `call` 同步返回 `Result`，额度耗尽立刻拒绝。

**回看**　[03 · 谁能为哪个类型实现 trait][p03-orphan] · [09 · 给不同方法选择够用的泛型约束][p09-bounds] · [11 · 上下游的 `Item` 有何不同][p11-item]

<a id="hrtb"></a>

### 3　每次调用的借用都可以不同

`replay` 的循环里，`input.lines()` 取得 `Iterator<Item = io::Result<String>>` 的具体实现，每次迭代产生一个新的 `String`。`line?` 得到 `path`，调用时 `&path` 转成 `&str`。响应借用这行，写完后就能释放它。下一轮的 `String` 有全新的借用范围。

`for<'a> Service<&'a str, Response = &'a str, Error = Rejection>` 是[高阶 trait 约束](https://doc.rust-lang.org/reference/trait-bounds.html#higher-ranked-trait-bounds)，英文缩写 HRTB。自然读法是“对函数体可能选取的任意借用期 `'a`，这个服务都能接收该切片并给出在对应范围内可用的切片”。把 `'a` 只声明在 `replay<'a, S>` 上，则调用者能选定某一个较长的 `'a`，循环内新建的局部字符串未必能活那么久。

```rust
fn visit(f: impl for<'a> Fn(&'a str) -> &'a str) -> Vec<String> {
    let mut kept = Vec::new();
    for word in [" green ", " blue "] {
        let local = word.to_string();
        kept.push(f(&local).to_owned());
    }
    kept
}
assert_eq!(visit(str::trim), ["green", "blue"]);
```

这里为跨轮次保存结果使用 `to_owned`。项目在每一轮立刻输出，无须复制尾部。生命周期只约束引用能用多久，单凭签名不能证明返回值真的指向输入内部。`Echo` 的实现和指针测试才确认这一点。

**接着读**　[22 · 让关联类型随这次借用改变][p22-gat]

<a id="dispatch"></a>

### 4　同一个 replay，两个入口

[main.rs](https://github.com/jichen2002/rust-by-reading/blob/master/projects/12-middleware/src/main.rs) 选择传入哪种引用。先看 `mode.as_deref().and_then(|s| s.to_str())`。`mode` 拥有一个可能缺失的系统字符串，`as_deref` 把 `Option<OsString>` 借成 `Option<&OsStr>`，`and_then` 接上 UTF-8 检查，得到 `Option<&str>`。缺少参数和编码无效都会走兜底分支。模式 `(Some("dynamic"), None)` 还要求第二次 `args.next()` 取不到额外参数。可对照 [02 的命令行入口][p02-cli]。

`S: ?Sized` 放宽泛型参数默认的 `Sized` 要求。函数手里只有 `&mut S`，不必知道被引用对象在编译期的确切大小。

| 模式 | `S` 是什么 | 调用怎样找到实现 |
|---|---|---|
| `static` | `Prefix<Limit<Echo>>` | 编译器按具体类型生成代码，允许内联 |
| `dynamic` | `dyn for<'a> Service<…>` | trait 对象引用携带数据指针和虚表信息，外层通过虚表分发 |

`Box<Endpoint>` 把服务链装进一个拥有所有权的堆分配。`&mut *service` 只临时借出里面的对象。`dyn` 决定分发方式，堆分配来自这里选择了 `Box`，也能直接从已有值借出 `&mut Endpoint`。外层包装内部仍保留具体的 `Limit<Echo>` 类型。`Endpoint` 别名里省略的对象生命周期默认为 `'static`，约束实现者持有的数据，和每行输入的短借用互不冲突。

为什么这里可以写 `dyn Service`？`Request` 是 trait 的参数，调用 `call` 时无须再选择新的方法级类型参数。接收者是 `&mut self`，对象类型又指定了 `Response` 和 `Error`。给定本次切片的借用期 `'a`，调用方知道要传入 `&'a str`，也知道返回 `Result<&'a str, Rejection>`。`for<'a>` 允许借用期随行改变。对照 [22 中返回 `impl Future` 的方法][p22-dyn]，那里还需要解决不同实现各自返回不同 Future 类型的问题。

[集成测试](https://github.com/jichen2002/rust-by-reading/blob/master/projects/12-middleware/tests/cli.rs) 让两个模式读取相同字节，分别核对退出状态、标准输出和标准错误。再把第二行换成非法 UTF-8，`BufRead::lines` 给出 `Err`，`line?` 从 `replay` 提前返回。第一行的 `200 ok` 仍然可见。对比路径不匹配时写出 `404` 后继续读下一行，就能分清 `io::Error` 与 `Rejection` 由哪一层处理。

**回看**　[08 · 各分支先转成同一种 `Response`][p08-response]

可对照 Rust Reference 的[关联类型](https://doc.rust-lang.org/reference/items/associated-items.html#associated-types)、[trait 对象](https://doc.rust-lang.org/reference/types/trait-object.html)及标准库的 [BufRead::lines](https://doc.rust-lang.org/std/io/trait.BufRead.html#method.lines)。

[lookup]: ../../READING.md#lookup
[p02-cli]: ../02-minigrep/GUIDE.md#cli
[p03-orphan]: ../03-spanfmt/GUIDE.md#orphan
[p07-limit]: ../07-httpcheck/GUIDE.md#limit
[p08-response]: ../08-kvserve/GUIDE.md#response
[p09-bounds]: ../09-lru-cache/GUIDE.md#bounds
[p11-item]: ../11-iterkit/GUIDE.md#item
[p22-dyn]: ../22-mini-service/GUIDE.md#dyn
[p22-gat]: ../22-mini-service/GUIDE.md#gat
[p22-order]: ../22-mini-service/GUIDE.md#order
[r-dispatch]: ../../READING.md#r-dispatch
[r-limits]: ../../READING.md#r-limits
[r-types]: ../../READING.md#r-types
