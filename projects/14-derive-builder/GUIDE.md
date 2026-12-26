## 把 `Job::builder()` 追到编译阶段

**相关路线**　[宏展开][r-macros] · [符号与库速查][lookup]

[调用方](https://github.com/jichen2002/rust-by-reading/blob/master/projects/14-derive-builder/src/jobs.rs) 中的 `!支付|错误率上升` 要变成一个 `Job<'_, &str>`。先忽略宏的实现，沿着这行输入走一次，再看哪些步骤发生在编译阶段。

<a id="call"></a>

### 1　调用方只看得到三个字段

`Job<'a, T>` 借用一个标签 `&'a str`，按值保存一份正文 `T`，另有一个 `bool` 标记。`where T: Display` 允许正文在输出时使用 `{}` 格式化。CLI 选择 `T = &str`，所以正文和标签都可以借用输入。测试用数字作正文，证明设置方法保留了泛型。

`parse` 只有一份借用输入。返回类型 `Result<Job<'_, &str>, &'static str>` 中，`'_` 让编译器推断标签的生命周期，正文引用也通过省略规则跟随输入。错误消息来自字符串字面量，独立于这一行的存活时间。

| 执行到 | label 槽位 | body 槽位 | urgent 槽位 |
|---|---|---|---|
| `Job::builder()` | None | None | None |
| `builder.urgent(true)` | None | None | Some(true) |
| `builder.label(label)` | Some("支付") | None | Some(true) |
| `builder.body(body)` | Some("支付") | Some("错误率上升") | Some(true) |

调用 `build()` 消耗构建器，把三个值按声明顺序取出。没有 `!` 的那一行跳过 `urgent` 调用，最后用 `bool::default()` 得到 `false`。没有正文时，`body` 仍为 `None`，由 `ok_or(...)?` 提前返回错误。

[命令行入口](https://github.com/jichen2002/rust-by-reading/blob/master/projects/14-derive-builder/src/main.rs) 先用 `args_os` 保留系统路径，再用 `fs::read_to_string` 读入 UTF-8 文本。`render(&input)` 在内存中组装报告。假如第二行是 `支付|`，`split_once('|')` 仍能返回两段切片，但 `body` 为空，程序跳过设置。错误沿下列路径返回。

| 经过哪一步 | 失败时得到什么 |
|---|---|
| `build()`，再由 `parse` 原样返回 | `Err("缺少字段 body")`，错误值是 `&'static str` |
| `render` 里的 `map_err` | 用从 0 开始的 `i` 加一，得到带行号的 `String`。`?` 提前返回，第一行留在局部缓冲里的内容一并释放 |
| `run` 里的 `jobs::render(&input)?` | 错误类型已经是 `String`，直接传给 `main`。标准输出的 `write_all` 尚未执行 |
| `main` | `eprintln!` 写诊断，`ExitCode::FAILURE` 告知调用进程失败 |

[集成测试](https://github.com/jichen2002/rust-by-reading/blob/master/projects/14-derive-builder/tests/cli.rs) 会分别检查退出码、诊断和空的标准输出。整份报告在校验成功后才开始写，真正写设备时若遇到故障，已经写出的字节仍可能可见。

下面的普通 Rust 片段演示一个槽位怎样改变，不依赖任何宏库。

```rust
struct Draft<T> { body: Option<T> }

impl<T> Draft<T> {
    fn body(mut self, value: T) -> Self {
        self.body = Some(value);
        self
    }
}

let start = Draft { body: None };
let ready = start.body(String::from("旧")).body(String::from("新"));
assert_eq!(ready.body.as_deref(), Some("新"));
```

`mut self` 允许修改已经归这个方法所有的值。尾表达式 `self` 把所有权传给下一次调用。赋值给同一槽位时旧值被丢弃。整个过程没有要求 `T: Clone`。若条件分支只写 `builder.urgent(true);` 而不接回返回值，后续继续使用原来的 `builder` 就会遇到移动错误。

**回看**　[05 · 谁生成解析代码，谁在运行时读数据][p05-derive]

<a id="tokens"></a>

### 2　过程宏收到的到底是什么？

打开 [宏入口](https://github.com/jichen2002/rust-by-reading/blob/master/projects/14-derive-builder/builder-macro/src/lib.rs)。编译调用方时，`rustc` 在构建机器上加载过程宏，遇到 `#[derive(Builder)]` 就把结构体声明的词法单元交给 `derive_builder`。编译器把返回的代码和原声明一起编译。以后启动命令行程序时，调用的是已经生成的 `Job::builder()` 等方法，无须再运行过程宏。宏定义和使用放在两个包里，`builder-macro` 是 Cargo 包名，Rust 路径中的 `builder_macro` 使用下划线。

`#[proc_macro_derive(Builder, attributes(builder))]` 注册一个派生宏和它识别的辅助属性。字段上的 `#[builder(default)]` 由本项目定义语义。编译器会保留原始结构体并追加宏返回的定义。若展开函数又输出一份同名的原结构体，就会重复定义。

| 阶段 | 主要类型 | 输入变成了什么 |
|---|---|---|
| 编译器入口 | `proc_macro::TokenStream` | 标识符、字面量、标点和分组等词法单元组成的流 |
| `parse_macro_input!` | `syn::DeriveInput` | 含 `ident`、`vis`、`generics`、`data` 等字段的语法树 |
| `expand` | `syn::Result<proc_macro2::TokenStream>` | 生成的新定义，或带源码位置的错误 |
| `.into()` | `proc_macro::TokenStream` | 交回编译器继续解析和类型检查的代码 |

`Data::Struct` 和 `Fields::Named` 两次匹配筛出具名结构体。此时每个 `field.ident` 都有值，才能把 `Option<Ident>` 中的字段名借出来。`Ident` 表示代码标识符。`format_ident!("{}Builder", name)` 构造的是一个新标识符 `JobBuilder`，普通的 `format!` 只会得到文本。

`defaulted` 按路径找辅助属性，用 `parse_args::<syn::Ident>()` 读取括号里的一个名字。未知或重复标记会返回 `syn::Error`。`unwrap_or_else(Error::into_compile_error)` 只在出错时调用转换函数，生成编译诊断。

**回看**　[13 · 一条规则怎样重复生成字段][p13-expand]

**接着读**　[18 · 构建脚本怎样编译并链接 C 代码][p18-build] · [23 · 用属性宏改写异步函数体][p23-attribute] · [23 · 过程宏怎样在编译时替换表达式][p23-function-macro]

<a id="error-stages"></a>

#### 同一段代码里的两个问号，分别从哪里返回？

先圈出 `quote! { … }` 的边界。它把模板变成词法单元，`#id` 会插入字段名。模板中的 `?` 也会被写入生成的代码。以必填的 `body` 为例，生成的表达式可读作 `self.body.ok_or("缺少字段 body")?`。

| 位置 | 什么时候求值 | 成功时取出什么 | 出错时从哪里返回 |
|---|---|---|---|
| 宏实现的 `defaulted(field)?` | 编译调用方，`expand` 逐个检查字段时 | 从 `syn::Result<bool>` 取出是否有默认值，决定生成哪段代码 | 从 `expand` 返回 `Err(error)`，其中 `error` 是 `syn::Error`，入口把它转换为编译诊断 |
| 模板里的 `self.#id.ok_or(…)?` | 运行程序，调用生成的 `build()` 时 | 对 `body`，从 `Result<T, &'static str>` 取出正文 `T` | 从 `build` 返回 `Err("缺少字段 body")`，调用者仍能处理这个值 |

[宏入口的文档测试](https://github.com/jichen2002/rust-by-reading/blob/master/projects/14-derive-builder/builder-macro/src/lib.rs) 把 `Job` 简化成两个字段。`urgent` 标上 `#[builder(default)]` 后，不设正文就调用 `build()` 会得到运行时错误，补上正文后得到 `urgent == false`。只把属性改为 `#[builder(optional)]`，编译器就会在该属性上报错，哪怕还没写任何一次 `build()` 调用。

**回看**　[05 · 多种错误怎样转成同一个返回类型][p05-output]

<a id="generics"></a>

### 3　同一组泛型，为什么要拆开？

把 `generics.split_for_impl()` 的返回元组按出现位置排好。对下面这个声明，常量参数有默认值。

```text
struct Batch<T, const N: usize = 2> where T: Copy { values: [T; N] }
```

| 位置 | 变量 | 写入生成代码的内容 |
|---|---|---|
| 新结构体声明 | `generics` | `<T, const N: usize = 2>` |
| `impl` 声明 | `impl_params` | `<T, const N: usize>` |
| 具体类型使用处 | `args` | `<T, N>` |
| 左花括号之前 | `predicates` | `where T: Copy` |

`Job` 还带有生命周期实参 `'a`。把字段类型 `&'a str` 放进构建器时，构建器也必须声明这份生命周期。`split_for_impl` 让声明和使用处各自保留合法语法，避免把默认值复制进 `impl` 参数列表。

[`jobs.rs` 中的测试](https://github.com/jichen2002/rust-by-reading/blob/master/projects/14-derive-builder/src/jobs.rs) 使用带 `extra: T` 字段的 `Batch`。`Batch::<u32>::builder()` 显式写出 `T`，省略的 `N` 用默认值 2。另一处 `Batch::builder().values([4])` 把整组参数交给类型推断，数组长度把 `N` 确定为 1。这里的 `const N: usize = 2` 是类型声明上的参数默认值，`#[builder(default)]` 则决定 `build` 怎样填入未设置的字段，两者各自生效。

只有标了默认值的字段需要满足 `Default`。宏取出相应的字段类型，以 `parse_quote!` 建立新的谓词，放到 `build` 方法的 `where` 子句上。例如 `Vec<T>: Default` 并不要求每个元素 `T` 实现 `Default`。这个约束在编译时检查，即使调用者每次都会主动设置这个字段，也必须成立。

**回看**　[09 · 给不同方法选择够用的泛型约束][p09-bounds]

<a id="expanded"></a>

### 4　看一次重复生成，再读展开版

对照 [13 的声明宏重复][p13-expand]。那里 `$( … ),*` 重复的是匹配到的字段，这里 `quote!` 接收一段 Rust 语法模板。`#id` 插入变量里的标识符，`#ty` 插入字段类型，`#( ... )*` 同步遍历其中使用的序列。宏循环每次把字段名、类型和初始化表达式分别存进三个向量，保证同一位置描述同一字段。

```text
#(#names: ::core::option::Option<#types>,)*
```

对 `Job` 而言，生成的是下面三个字段。显式使用 `::core` 路径，可以避开调用者恰好定义的同名 `Option`。

```text
label: ::core::option::Option<&'a str>,
body: ::core::option::Option<T>,
urgent: ::core::option::Option<bool>,
```

现在按顺序打开[手写展开对照](https://github.com/jichen2002/rust-by-reading/blob/master/projects/14-derive-builder/src/expanded.rs)。第一段给每个字段增加一个可空槽位。第二段给原结构体添加 `builder()`。第三段给构建器添加三个设置方法和一个 `build()`。这里为可读性用了短路径，并把宏生成的静态报错文本直接写出来。

如果原字段本来就是 `Option<T>`，对应槽位是 `Option<Option<T>>`。从未设置是外层 `None`，主动设置为空是 `Some(None)`。未标记默认值的字段只接受后者或具体值，这正是宏不必猜测字段类型含义的原因。

`handwritten_and_derived_agree` 同时调用手写版与派生版，对照覆盖、默认值和缺字段三条路径。宏库单元测试中的 `syn::parse_str(source)` 把字符串解析成 `DeriveInput`，再把这些语法合法但不满足本宏要求的声明交给 `expand`。例如，元组结构体 `struct X(String);` 能被 `syn` 解析，`expand` 却找不到可用作方法名的具名字段。`unwrap_err()` 断言展开失败，`contains(reason)` 再核对诊断的具体原因。

**回看**　[13 · `$crate` 怎样找到定义宏的库][p13-hygiene]

### 核对依据

[Rust Reference 的派生宏](https://doc.rust-lang.org/reference/procedural-macros.html#derive-macros) · [TokenStream](https://doc.rust-lang.org/proc_macro/struct.TokenStream.html) · [syn 2 的 Generics::split_for_impl](https://docs.rs/syn/2/syn/struct.Generics.html#method.split_for_impl) · [quote! 的插值与重复](https://docs.rs/quote/1/quote/macro.quote.html)

[lookup]: ../../READING.md#lookup
[p05-derive]: ../05-slowlog/GUIDE.md#derive
[p05-output]: ../05-slowlog/GUIDE.md#output
[p09-bounds]: ../09-lru-cache/GUIDE.md#bounds
[p13-expand]: ../13-logmacro/GUIDE.md#expand
[p13-hygiene]: ../13-logmacro/GUIDE.md#hygiene
[p18-build]: ../18-rust-ffi/GUIDE.md#build
[p23-attribute]: ../23-mini-tracing/GUIDE.md#attribute
[p23-function-macro]: ../23-mini-tracing/GUIDE.md#function-macro
[r-macros]: ../../READING.md#r-macros
