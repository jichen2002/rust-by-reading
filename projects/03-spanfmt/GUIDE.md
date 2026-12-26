## 从一次 90s 走到 1m 30s

**相关路线**　[错误与短路][r-errors] · [泛型与关联类型][r-types] · [符号与库速查][lookup]

在 [入口](https://github.com/jichen2002/rust-by-reading/blob/master/projects/03-spanfmt/src/main.rs) 中搜索 `raw.parse::<Span>()` 和 `"{span}"`。两处都没写换算公式。沿着这两处的类型去 [库](https://github.com/jichen2002/rust-by-reading/blob/master/projects/03-spanfmt/src/lib.rs) 里找实现，就能看见标准库是如何使用自定义类型的。

<a id="parse"></a><a id="p03-parse"></a>

## 1　从调用者选的类型找到对应实现

`pub struct Span(u64);` 声明一个元组结构体。`Span` 与 `u64` 是两个类型，两者不能直接混用。字段按位置编号，`self.0` 取第一个字段。字段前没有 `pub`，所以外部的命令行代码不能直接用 `Span(90)` 构造值，避免猜 90 代表哪种单位。库可以控制如何把外部输入变成毫秒。

| 代码 | 中文读法 | 在这里能做什么 |
|---|---|---|
| `impl Span` | 为 Span 增加固有方法或关联函数 | 自己选择名字与签名，例如 `as_millis` |
| `impl FromStr for Span` | 为 Span 实现标准库的 FromStr | 按接口要求定义 `Err` 和 `from_str` |
| `impl Display for Span` | 让格式化系统知道怎样显示 Span | 用 `fmt` 把内容交给格式化器 |

Go 读者熟悉通过方法集满足接口。这里的普通 trait 需要编译器能找到相应的实现。单独写一个同名固有方法，`str::parse` 仍然找不到 `FromStr` 实现。反过来，`Span` 可以同时实现多个 trait。第一眼看到的 `#[derive(Debug, PartialEq, Eq)]` 也会生成 trait 实现。用测试中的 `assert_eq!(raw.parse::<Span>(), Err(ParseSpanError::Overflow))` 来拆解它们。

- `PartialEq` 提供 `==` 和 `!=`。两个 `Result` 先比较变体，同为 `Ok` 时比较两个 `Span`，同为 `Err` 时比较两个错误。即使这条断言预期失败值，两边的成功类型也必须能比较。
- `Debug` 让断言失败时可以用 `{:?}` 展示双方的值。命令行里的 `{span}` 则使用手写的 `Display`。
- [`Eq`](https://doc.rust-lang.org/std/cmp/trait.Eq.html) 没有增加方法，它还要求自反性，即每个值都与自身相等。`u64` 满足这个条件。相反，`f64::NAN` 和自身比较都不相等，所以 `f64` 支持 `PartialEq`，却没有实现 `Eq`。

**接着读**　[05 · 谁生成解析代码，谁在运行时读数据][p05-derive]

<a id="orphan"></a>

### 为什么这个实现写在库里？

`Span` 是本库定义的新类型，所以本库可以为它实现来自标准库的 `Display`。观察下面两个简化声明。第一个只给已有类型起别名，第二个真正声明了本地类型。两段都试图把存储的整数显示为毫秒。

```compile_fail,E0117
use std::fmt;
type Millis = u64;
impl fmt::Display for Millis { // E0117，别名仍代表标准库已有的 u64
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self:?}ms")
    }
}
```

```rust
use std::fmt;
struct Millis(u64);
impl fmt::Display for Millis {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}ms", self.0)
    }
}
assert_eq!(Millis(90).to_string(), "90ms");
```

这就是[孤儿规则](https://doc.rust-lang.org/reference/items/implementations.html#orphan-rules)在这里的作用。对 `Display` 这种没有其他类型实参的外部 trait，当前 crate 需要自己的类型。即使 `main.rs` 和 `lib.rs` 在同一个包里，它们也各自编译成独立的 crate。命令行可以使用库里的实现，不能在自己的 crate 里重新为库的 `Span` 定义 `Display`。

**接着读**　[12 · 谁选择请求类型，谁决定响应类型][p12-associated]

<a id="inference"></a>

### parse 的返回类型从哪里来？

把 `raw.parse::<Span>()` 拆开。`raw` 是 `&str`，方法 `parse` 由 `str` 提供。表达式位置的 `::<Span>` 指定泛型实参，选中了这一次要得到的类型。也可让上下文推断。下面用同样实现了 `FromStr` 的标准库类型对照。

```rust
use std::str::FromStr;

let a = "90".parse::<u64>();
let b: Result<u64, _> = "90".parse();
let c = <u64 as FromStr>::from_str("90");
assert_eq!(a, b);
assert_eq!(b, c);
```

第三行的 `<u64 as FromStr>` 明确指定“在 u64 的 FromStr 实现中找这个函数”。将目标换成 `Span`，输入换成 `"90s"`，得到的类型逐层确定如下。

| 谁提供信息 | 已确定的类型 |
|---|---|
| 调用者选定 `parse::<Span>` | 目标类型是 `Span` |
| 进入 `impl FromStr for Span` | `Self` 就是 `Span` |
| 该实现写下 `type Err = ParseSpanError;` | `Self::Err` 就是 `ParseSpanError` |
| 代入 `Result<Self, Self::Err>` | `Result<Span, ParseSpanError>` |

调用者可以换目标类型，不能单独为同一份实现换一个错误类型。`Self` 是类型名，`self` 是当前接收者的值。`from_str` 还没有现成的时长，所以它是接收输入文本的关联函数。`as_millis(&self)` 则借用一个已经构造好的时长，等价于把接收者写成 `self: &Self`。

**接着读**　[04 · 参数和返回位置的 `impl Trait`][p04-generic] · [05 · 从上下文推断 JSON 的目标类型][p05-parse] · [11 · 上游类型怎样决定 `first` 的返回值][p11-first] · [11 · 上下游的 `Item` 有何不同][p11-item]

<a id="error"></a>

## 2　解析、换算与失败路径

`"90s"` 上第一次令闭包返回真的字符是 `'s'`，`find` 给出 `Some(2)`。这里的 `2` 是字节偏移量，`split_at(2)` 得到两个指向原字符串的切片 `"90"` 与 `"s"`。若输入为 `"90秒"`，切分点依旧是 2，后缀整体作为未知单位保留下来。若找不到非数字字符，`unwrap_or(input.len())` 用字符串末尾的位置切出空单位。

`match unit` 是表达式。`"s" => SECOND` 贡献 `1_000u64`，下划线仅方便读数字。`other` 是绑定尚未匹配的后缀的模式。该分支用 `return Err(…)` 离开解析函数，所以无需再产生一个用于乘法的数。错误里保存 `other.to_owned()` 得到的 `String`，即使输入随后释放，报错仍可显示原后缀。

接下来有两道独立检查。

| 输入 | `parse::<u64>()` | `checked_mul(factor)` |
|---|---|---|
| `90s` | `Ok(90)` | `Some(90000)` |
| `18446744073709551616ms` | 数字超出范围 | 解析已退出 |
| `18446744073709551615s` | `Ok(u64::MAX)` | `None` |

`Result::map_err(|_| ParseSpanError::Overflow)` 仅在失败时调用闭包。这里已经排除了空串和非数字，才可以把底层错误统一归为越界。`Option::ok_or` 把缺失的乘积变成相同类型的错误。两次 `?` 都先尝试取成功值，失败就从 `from_str` 返回。最后 `Ok(Self(millis))` 包装新建的时长。调用者的 `match` 决定是打印时长还是报告错误。

`enum` 每次只处在一个变体中。`MissingNumber` 和 `Overflow` 无需额外数据，`UnknownUnit(String)` 携带一个字符串。错误的 `fmt` 按变体穷尽匹配，新增变体时编译器会提醒此处缺少选择。匹配 `&self` 时，`Self::UnknownUnit(unit)` 中的 `unit` 会按引用绑定，不会从借来的错误里夺走字符串。`{unit:?}` 使用 `Debug`，会把空单位显示成可见的 `""`。

**回看**　[01 · 读入 UTF-8，失败时从 `main` 返回][p01-input]

**接着读**　[04 · 空串为什么通过 `all` 却无法解析][p04-args] · [05 · 首错即停、保留错误或跳过坏行][p05-collect]

<a id="display"></a>

## 3　显示已有的值

进入 `Display::fmt` 时 `self` 借用 `Span(90000)`。除法取整，`%` 取余。依次得到 `(1, "m")`、`(30, "s")`、`(0, "ms")`。第一次写出 `1m` 后分隔符变成空格，第二次写出 ` 30s`，第三次跳过。`for (value, unit) in parts` 逐个取出固定长度数组中的元组，并在循环模式里就地拆开。

`f: &mut Formatter<'_>` 中外层 `&mut` 让当前实现可以独占地向格式化器写入。`Formatter` 自己还带有生命周期参数，`'_` 让编译器推断它。两层借用各自有作用。`write!` 在这里直接写入 `f`，不用先为每段创建 `String`。`fmt::Result` 是 `Result<(), fmt::Error>`，表示向目标写入能否完成。解析错误早在构造 `Span` 时就已处理。

回到入口，`writeln!` 向标准输出写入，可能得到 `io::Error`。`if let Err(error) = …` 只处理写入失败的情况。`ExitCode` 将结果交给进程调用者。若调用方希望得到拥有文本的字符串，`Display` 还会通过标准库提供的通用实现带来 `.to_string()`。同一个显示规则由此服务两种输出目标。

**回看**　[01 · `writeln!` 把值写到哪里][p01-output]

<a id="cli-result"></a>

### 入口和测试怎样区分两类失败？

`arg.as_deref()` 把 `Option<OsString>` 变成 `Option<&OsStr>`，这一步只借用。再调用 `to_str()` 验证编码，成功才得到 `&str`。`arg` 留在外层保存原始参数，这和 [02 查询词的借用][p02-cli] 相同。`(Some(raw), None)` 同时检查参数存在且没有多余参数。

在 [集成测试](https://github.com/jichen2002/rust-by-reading/blob/master/projects/03-spanfmt/tests/cli.rs) 里，`"1h"` 有两种观察方式。直接调用 `parse` 可以断言错误变体携带 `"h"`。把它传给命令行，还要检查 `eprintln!` 把诊断送到了标准错误，`ExitCode::FAILURE` 让父进程看到了失败状态，标准输出没有混入任何消息。

核对 [str::parse](https://doc.rust-lang.org/std/primitive.str.html#method.parse)、[FromStr](https://doc.rust-lang.org/std/str/trait.FromStr.html)、[关联类型](https://doc.rust-lang.org/reference/items/associated-items.html#associated-types)、[checked_mul](https://doc.rust-lang.org/std/primitive.u64.html#method.checked_mul) 和 [Display](https://doc.rust-lang.org/std/fmt/trait.Display.html)。

[lookup]: ../../READING.md#lookup
[p01-input]: ../01-textstat/GUIDE.md#input
[p01-output]: ../01-textstat/GUIDE.md#output
[p02-cli]: ../02-minigrep/GUIDE.md#cli
[p04-args]: ../04-tail/GUIDE.md#args
[p04-generic]: ../04-tail/GUIDE.md#generic
[p05-collect]: ../05-slowlog/GUIDE.md#collect
[p05-derive]: ../05-slowlog/GUIDE.md#derive
[p05-parse]: ../05-slowlog/GUIDE.md#parse
[p11-first]: ../11-iterkit/GUIDE.md#first
[p11-item]: ../11-iterkit/GUIDE.md#item
[p12-associated]: ../12-middleware/GUIDE.md#associated
[r-errors]: ../../READING.md#r-errors
[r-types]: ../../READING.md#r-types
