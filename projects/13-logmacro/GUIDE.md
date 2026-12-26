## 从一条慢请求读懂声明宏

**相关路线**　[宏展开][r-macros] · [符号与库速查][lookup]

输入 `/search 500`。[main.rs](https://github.com/jichen2002/rust-by-reading/blob/master/projects/13-logmacro/src/main.rs) 已经取得 `path: &str` 和 `ms: u64`。接下来这一行里，没有名为 `route` 的变量，也没有把 `Warn` 引进当前作用域。为什么程序仍然能编译？

```text
event!(&mut out, Warn, "慢请求", route = path, elapsed_ms = ms)?;
```

先看感叹号。这里让编译器把括号里的词法单元交给 `event` 宏。宏可以匹配它们的语法形状，生成另一个 Rust 表达式。输入数据到达前，两个分支中的宏都已经展开、完成类型检查。到底执行哪一支，仍由运行时的 `ms >= 500` 决定。

<a id="match"></a>

### 1　按规则拆开调用

在 [lib.rs](https://github.com/jichen2002/rust-by-reading/blob/master/projects/13-logmacro/src/lib.rs) 底部读 `macro_rules! event`。`=>` 左边是匹配器，右边是根据匹配结果产生新代码的模板。`$` 后跟宏的元变量。下面按位置把这一条调用代进去。

| 匹配部分 | 本次绑定 | 为什么用这种片段 |
|---|---|---|
| `$out:expr` | `&mut out` | 调用者给出一个表达式，借用也能传入 |
| `$level:ident` | `Warn` | 级别是变体名，要拼入类型路径 |
| `$message:expr` | `"慢请求"` | 可以换成返回 `&str` 的表达式 |
| `$(, $name:ident = $value:expr)*` | 两对名字和值 | 每轮包含一个前导逗号、字段名、等号和表达式 |
| `$(,)?` | 本次匹配零次 | 最后允许单独一个逗号 |

匹配阶段的 `=` 是分隔符。`route = path` 在这里没有给变量赋值。`*` 允许零次或多次，若想强制至少一项可以用 `+`。最后的 `?` 表示匹配零次或一次，调用末尾的 `?` 才是错误传播。

`expr` 检查这里能否作为表达式被解析，无法保证它有正确的类型。把 `Warn` 写成 `Warning` 可以匹配 `ident`，等编译器寻找 `Level::Warning` 时才失败。把值写成没有实现 `Display` 的类型，也是在展开后的类型检查中失败。

<a id="expand"></a>

### 2　展开后只剩一次普通函数调用

为便于阅读，将 `$crate` 写成库的实际路径，并把两次 `stringify!` 化成对应的字面量。下面的片段沿用调用点的三个局部变量。

```text
logmacro::emit(
    &mut out,
    logmacro::Level::Warn,
    "慢请求",
    &[
        ("route", &(path) as &dyn ::core::fmt::Display),
        ("elapsed_ms", &(ms) as &dyn ::core::fmt::Display),
    ],
)?;
```

模板里的 `$( … ),*` 对每一对捕获结果生成一个元组，中间用逗号连接。`stringify!(route)` 取标识符的文本拼写，结果为 `&'static str`。这一步完全不要求有叫 `route` 的变量。`&(path)` 借的是一个 `&str`，`&(ms)` 借的是 `u64`。把它们都转为 `&dyn Display`，才能放进同一种元组组成的数组。调用 `emit` 时，数组的引用再转换成切片。若没有字段，空数组也能从形参获得目标类型。

**对照阅读**　先看[05 · 使用派生宏的一端][p05-derive]，再看[14 · 过程宏怎样读取输入][p14-tokens]和[14 · 实际生成的方法][p14-expanded]。如果只想替换一个表达式，读[23 · 在编译时处理名称][p23-function-macro]。

<a id="fields-json"></a>

#### 从字段切片到 JSON 数组

`emit` 接到 `fields: &[(&str, &dyn Display)]`，只在调用期间借用字段。以第二个字段为例，依次追踪 `elapsed_ms = ms` 怎样变成 `["elapsed_ms","500"]`。

| 操作 | 当前类型 | 发生了什么 |
|---|---|---|
| `fields.iter()` 交付一项 | `&(&str, &dyn Display)` | 借出整个元组，两个字段原本就各是一份引用 |
| 闭包参数 `(key, value)` | `key: &&str`，`value: &&dyn Display` | 模式匹配借来的元组，编译器按引用绑定各字段 |
| `(*key, value.to_string())` | `(&str, String)` | 复制字段名引用。标准库给实现 `Display` 的类型提供 `ToString`，格式化时由具体字段值决定显示内容 |
| `collect()` | `Vec<(&str, String)>` | 左边的 `Vec<_>` 指定容器，元素类型从闭包返回值推出。到这里才开始遍历，重名字段也保留 |

**回看**　[05 · 多种错误怎样转成同一个返回类型][p05-output]

<a id="reborrow"></a><a id="p13-reborrow"></a>

#### 为什么写完 JSON 还能补换行？

[`serde_json::to_writer`](https://docs.rs/serde_json/latest/serde_json/fn.to_writer.html) 的第一个参数是按值传入的 `W: Write`。直接传 `out` 会让 `W` 取成这个可变引用的类型，把引用本身移走。`&mut *out` 先定位被引用的写入器，再创建一份使用期更短的可变引用交给它。下面用同样按值接收写入器的函数演示。

```rust
use std::io::{self, Write};

fn put(mut writer: impl Write) -> io::Result<()> {
    writer.write_all(b"[]")
}
let mut bytes = Vec::new();
let out = &mut bytes;
put(&mut *out).unwrap();
writeln!(out).unwrap();
assert_eq!(bytes, b"[]\n");
```

只把调用改成 `put(out)`，`out: &mut Vec<u8>` 没有实现 `Copy`，下一行就无法再借用它了。

```compile_fail,E0382
use std::io::{self, Write};

fn put(mut writer: impl Write) -> io::Result<()> {
    writer.write_all(b"[]")
}
let mut bytes = Vec::new();
let out = &mut bytes;
put(out).unwrap();
writeln!(out).unwrap(); // E0382，out 已移入 put
assert_eq!(bytes, b"[]\n");
```

`to_writer` 的第二个参数借用三元组。`pairs` 移进元组，所有字段值都已经是字符串，所以耗时也带引号。编码器返回 `Result<(), serde_json::Error>`。遇到错误时，`?` 借助该库提供的 `From<serde_json::Error> for io::Error` 转换并提前返回，和 [05 的错误转换][p05-output] 一样要看外层函数的返回类型。成功时才执行 `writeln!(out)`，这次直接得到 `io::Result<()>`。测试 `writer_failure_is_returned` 故意提供只有两个字节的切片，验证写不下时错误会交还调用者。

[集成测试](https://github.com/jichen2002/rust-by-reading/blob/master/projects/13-logmacro/tests/events.rs) 用会改变计数器的 `next()` 连续生成两个字段值，再用普通函数直接写出期望日志。每个 `$value` 在展开模板中仅出现一次，因此两次计数恰好得到 1 和 2。宏也可以把一个表达式展开两次，那时带副作用的调用就会执行两遍。

**对照阅读**　[08 · 给读取加上限后怎样继续用原读取器][p08-read-limit] · [20 · 再借用一次，保留原来的任务引用][p20-reborrow]

<a id="hygiene"></a>

### 3　名字从哪里来？

`#[macro_export]` 把宏导出到定义它的 crate 根部，二进制入口可以 `use logmacro::event`。`$crate::emit` 总是从定义宏的 crate 寻找函数，即使依赖在调用处换过名字也可以定位。它不会绕过可见性检查，因此 `emit` 需要 `pub`。`::core::fmt::Display` 同样给出完整路径，调用者无需自己导入这个 trait。

`macro_rules!` 采用混合位置卫生规则。宏内写出的局部变量和从调用处带入的同名变量可以分开解析。下面用可独立运行的小例子把两者放在同一个块里。

```rust
macro_rules! pair {
    ($value:expr) => {{
        let count = 1;
        (count, $value)
    }};
}
let count = 7;
assert_eq!(pair!(count), (1, 7));
assert_eq!(count, 7);
```

外层花括号界定展开模板，内层花括号是生成的块表达式。元组第一项使用宏自己引入的 `count`，第二项由调用者传来。若简单做字符串替换就会误以为输出是 `(1, 1)`。对于函数和类型等名字，仍应显式选择路径，不能假定总从定义处寻找。

这种宏适合由调用者直接列出字段的场景。如果希望读取整个结构体、辨别字段属性并生成一批方法，下一篇会用过程宏来处理语法树。

**接着读**　[14 · 对照 `quote!` 和手写展开版][p14-expanded]

核对 [声明宏的片段与重复](https://doc.rust-lang.org/reference/macros-by-example.html#repetitions)、[宏卫生](https://doc.rust-lang.org/reference/macros-by-example.html#hygiene)、[stringify!](https://doc.rust-lang.org/std/macro.stringify.html) 与 [JSON 写出接口](https://docs.rs/serde_json/latest/serde_json/fn.to_writer.html)。

[lookup]: ../../READING.md#lookup
[p05-derive]: ../05-slowlog/GUIDE.md#derive
[p05-output]: ../05-slowlog/GUIDE.md#output
[p08-read-limit]: ../08-kvserve/GUIDE.md#read-limit
[p14-expanded]: ../14-derive-builder/GUIDE.md#expanded
[p14-tokens]: ../14-derive-builder/GUIDE.md#tokens
[p20-reborrow]: ../20-mini-reactor/GUIDE.md#reborrow
[p23-function-macro]: ../23-mini-tracing/GUIDE.md#function-macro
[r-macros]: ../../READING.md#r-macros
