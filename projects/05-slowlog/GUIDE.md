## 从一行 JSON 到最慢的登录请求

**相关路线**　[错误与短路][r-errors] · [闭包捕获][r-closures] · [宏展开][r-macros] · [测试与边界][r-tests] · [符号与库速查][lookup]

在仓库根目录运行一次查询。

```sh
cargo run -q -p slowlog -- query projects/05-slowlog/fixtures/access.ndjson --route /login
```

```json
{"id":"d4","route":"/login","elapsed_ms":312}
```

命令行、日志和输出都以文本出现。沿着 `main.rs` 中的 `run` 来看，程序真正用于判断的值经历了几次类型变化。

| 位置 | 这一步的结果 | 谁决定它的类型 |
|---|---|---|
| `Cli::parse()` | `Cli` 内含 `Command::Query { path, route }` | `main.rs` 的参数声明 |
| `input::load(&path)?` | `Vec<Record>` | `input.rs` 中 `load` 的成功类型 |
| `query::slowest(&rows, &route)` | `Option<&Record>` | `query.rs` 的查询签名 |
| `serde_json::to_writer(&mut out, &hit)?` | `()` | 编码成功时，输出已经交给写入器 |

<a id="modules"></a>

### 先顺着路径找到代码

这个包以 `src/main.rs` 为二进制 crate 的根。`mod input;` 和 `mod query;` 分别把两个文件里的定义放进同一个 crate 的两个子模块。`use` 改变当前作用域里可以直接写哪些名字。例如 `input.rs` 的 `use crate::query::Record;` 从根找到相邻模块的类型，后面就能简写成 `Record`。

`pub(super)` 把访问范围放宽到父模块及其后代。`query::Record` 对 `input` 可见，但它的私有字段仍归 `query` 管理。`input` 可以调用反序列化接口拿到完整记录，`query` 内的测试则可以按字段直接构造它。和 [02 同包的库与命令][p02-cli] 对照，这里的 `input` 与 `query` 无须各自编译成单独的库。

**回看**　[01 · 用 `use` 缩短路径][p01-notation]

<a id="derive"></a>

### 1. 编译时谁生成代码，运行时谁读数据？

这是本系列第一次在成员的 `Cargo.toml` 中声明第三方依赖。`[dependencies]` 属于 Cargo 的清单语法。`clap = { version = "4", features = ["derive"] }` 这一行向 Cargo 请求兼容主版本 4 的 `clap`，并启用它命名为 `derive` 的功能。`"4"` 表达兼容版本范围，工作区根目录的 `Cargo.lock` 记录本次解析出的具体版本，包括间接依赖。

feature 是包作者定义的一组可选能力。这里 `clap` 和 `serde` 各自都有一个叫 `derive` 的 feature，两个开关独立。启用它们后可以在代码中使用相应的派生宏。`serde_json = "1"` 采用更短的写法，没要求额外的 feature。标准库 `std` 由工具链提供，不需要列在这里。

| 在源码里看到的写法 | 编译时发生什么 | 运行时在哪里使用 |
|---|---|---|
| `#[derive(Parser)]` | `clap` 为 `Cli` 生成 `Parser` 等参数解析所需的实现 | `Cli::parse()` 读取并验证命令行 |
| `#[derive(Subcommand)]` | `clap` 用枚举定义子命令及参数 | `query` 对应 `Command::Query` 变体 |
| `#[derive(Deserialize)]` | `serde` 为 `Record` 生成从输入数据构造记录的实现 | `serde_json::from_str` 解析一条 JSON 时使用 |
| `#[derive(Serialize)]` | `serde` 为 `Record` 生成把记录交给序列化器的实现 | `serde_json::to_writer` 输出命中记录时使用 |
| `#[derive(Debug)]` | 标准库提供的派生能力，生成调试格式化实现 | 测试失败时，`unwrap_err` 可以用调试格式展示意外出现的成功值 |

Rust 的 `#[…]` 是属性语法。`derive` 后的名字选定派生宏。`use clap::{Parser, Subcommand};` 可以同时把 trait 和同名派生宏引入作用域，它们处在不同的名字空间。`#[derive(Parser)]` 中需要的是宏，`Cli::parse()` 使用的是 trait 提供的关联函数。用 `clap` 生成帮助时，结构体、变体和字段上的 `///` 注释也能成为帮助文字。

看样例中各个单词的去向。

- `#[command(subcommand)]` 让 `clap` 用 `command: Command` 接收子命令。`query` 选中 `Query`，接下来才能解析它的字段。
- `path: PathBuf` 没有标为选项，按位置接收日志文件路径。`PathBuf` 拥有系统路径，稍后可以借成 `&Path` 传给 `load`。
- `#[arg(long)]` 使 `route: String` 成为 `--route` 选项。此字段没有默认值，也没有用 `Option` 包起来，因此必须提供。少了它，`clap` 会先报错退出。
- `let Command::Query { path, route } = command;` 是解构模式。枚举只有一个变体，这种模式一定匹配，能直接用 `let`。两个字段分别移入局部变量。如果将来再加一个变体，编译器会要求在这里处理新的情况。

**回看**　[03 · 给时长类型实现标准库的 trait][p03-parse]

**接着读**　[13 · 一条规则怎样重复生成字段][p13-expand] · [14 · 从调用方看派生出来的方法][p14-call]

<a id="parse"></a><a id="p05-parse"></a>

### 2. `from_str` 只收到文本，怎么知道要返回 `Record`？

先跳到 `query.rs` 看目标。`Record` 的 `id` 和 `route` 是 `String`，`elapsed_ms` 是 `u64`。它们在这个模块里是私有字段。`pub(super)` 让父模块及其子模块可以使用 `Record` 类型，`input.rs` 通过 `use crate::query::Record;` 从当前 crate 的根模块找到它。派生的反序列化实现已经知道怎样构造各个字段，读取模块无须自己给字段赋值。

`input.rs` 中的 `parse_line` 返回 `Result<Record, serde_json::Error>`。最后的 `serde_json::from_str(line)` 是函数体的尾表达式，必须与这个返回类型一致。把推断补出来，就得到 `serde_json::from_str::<Record>(line)`。

1. `from_str` 是 `serde_json` 提供的泛型函数，可以解析成许多不同的目标类型。`::<Record>` 选择这次的目标类型，和调用 `parse::<u64>()` 时指定数字类型是同一种语法。
2. 目标类型要满足 `Deserialize<'de>`。这里的 `'de` 和反序列化时可借用的输入有关。本项目选择拥有两个字符串的 `Record`，所以解析成功后可以释放临时的行文本。数字可以直接存入 `u64`。
3. `serde` 提供接口和派生实现，`serde_json` 处理 JSON 的引号、转义和数字语法。比如 JSON 数字 `870` 能读成耗时，JSON 字符串 `"870"` 则会报告类型错误。

还有一道项目自己的约束。`parse_line` 先看 `line.trim_start().starts_with('{')`，要求输入是对象。结构体派生实现也可能从按字段顺序排列的数组读取数据，所以这里明确排除数组和空白行。`serde::de::Error::custom(…)` 通过 trait 提供的关联函数创建错误。外层 `Err` 和函数签名一起确定了具体错误类型 `serde_json::Error`。接下来仍由 JSON 解析器检查完整语法。

**文件里的第 2 行，为什么报错中还出现了第 1 行？** 用 `invalid.ndjson` 替换命令中的文件名。该文件第 2 行把耗时写成了字符串。`from_str` 每次只收到一行，所以它只能给出本次输入中的位置。知道文件名和物理行号的是调用者 `read_rows`。这两层位置会同时出现在错误消息里。

**对照阅读**　[03 · 指定 `Span` 后怎样推断错误类型][p03-inference] · [07 · 库的 `pub(crate)` 对命令可见吗][p07-cli]

<a id="map"></a>

### 3. 一条坏日志，怎样阻止整个查询？

回到 `load`。`File::open(path)` 失败时还没有行号，`map_err` 把 IO 错误转成 `LoadError::Open` 并保存路径。成功时 `?` 取出 `File`，用 `BufReader::new(file)` 加上读取缓冲，交给 `read_rows`。它接受 `impl BufRead`，所以测试也能用内存里的字节切片模拟文件。

`read_rows` 的调用链要从点号左侧和每一步的产出类型开始读。

| 写法 | 每次产出什么，或最终返回什么 | 什么时候发生 |
|---|---|---|
| `reader.lines()` | `io::Result<String>` | `BufRead` 提供这个方法。每次索取下一项才尝试读一行，IO 或 UTF-8 解码都可能失败 |
| `.enumerate()` | `(usize, io::Result<String>)` | 为每个结果配上从 0 开始的序号。错误也带序号 |
| `.map(…)` | `Result<Record, LoadError>` | 每次拿到一个元组才运行闭包。第一行的 `index` 为 0，因此报告行号用 `index + 1` |
| `.collect()` | `Result<Vec<Record>, LoadError>` | 驱动上面的迭代器，直到结束或首个错误 |

`|(index, result)|` 里的圆括号在做解构。这个闭包接收**一个元组参数**，并在参数位置拆成两个名字。它还从外层捕获 `path`，供构造错误时使用。只有哪个分支真的出错了，那个 `map_err` 才会执行 `path.to_owned()`，保存独立的 `PathBuf`。

每一行可能有两种失败。读取失败时，`result.map_err(…)?` 从当前闭包返回 `Err(LoadError::Read { … })`，不会调用 `parse_line`。读取成功后，才把 `&text` 交给解析器，第二个 `map_err` 把解析错误改成 `LoadError::Parse`。这里的尾表达式保留了整个 `Result`，正好是外层 `map` 要产出的元素。

<a id="collect"></a>

**谁让整次读取停下来的？** 闭包中的 `?` 只能结束这一次闭包调用。接下来的 `collect` 选择把这些元素收集成一个 `Result`。成功时逐项保留记录，遇到第一个 `Err` 就返回错误并释放之前收集的记录。后面的行不再交给解析闭包。底层读取缓冲区可能已经提前读到了更多字节。

把 `.collect()` 写成 `.collect::<Result<Vec<_>, _>>()`，两个下划线分别让编译器推断 `Record` 和 `LoadError`。若改成 `.collect::<Vec<_>>()`，结果会变成 `Vec<Result<Record, LoadError>>`，每个错误都保留在向量里，还会继续取下一项。决定行为的是目标类型提供的 `FromIterator` 实现。

下面用三段耗时文本单独演示这三种选择。它们依次代表一条合法记录、一条坏记录和后一条更慢的合法记录。

```rust
let values = ["24", "bad", "312"];

let strict = values.iter().map(|s| s.parse::<u64>()).collect::<Result<Vec<_>, _>>();
assert!(strict.is_err());

let all = values.iter().map(|s| s.parse::<u64>()).collect::<Vec<_>>();
assert_eq!(all.len(), 3);
assert!(all[1].is_err());

let skipped: Vec<_> = values.iter().filter_map(|s| s.parse::<u64>().ok()).collect();
assert_eq!(skipped, [24, 312]);
```

最后一条链里，`Result::ok()` 把错误丢掉变成 `None`，`filter_map` 只取 `Some` 中的值。得到一个看似完整的最大值 312，调用者却已经无法知道有一条记录未能解析。`slowlog` 需要对整份日志负责，所以采用第一种收集方式。

**从哪里来**　[03 · 数字解析和单位换算分开检查][p03-error]

**遇到坏数据怎么办**　[08 · 为什么重放不能跳过坏记录][p08-read-limit] · [09 · 用 `ok` 把不同失败合成缺失][p09-capacity] · [11 · 解析错误也能成为迭代器的一项][p11-parse-item] · [21 · 批次求和前，哪个错误会让解析停止][p21-future]

<a id="query"></a>

### 4. `slowest` 怎么从四行日志中选出 `d4`？

现在 `rows` 已经是一个 `Vec<Record>`。`run` 把它借给 `slowest`，参数位置的类型转换让 `&rows` 成为 `&[Record]`，也让 `&route` 成为 `&str`。把 `slowest<'a>(rows: &'a [Record], route: &str) -> Option<&'a Record>` 分成两段读。

- **借谁的数据？** 两个输入都有借用。只看省略了生命周期的输入，编译器无法判断返回引用应当关联哪一个。`<'a>` 在函数名后声明生命周期参数，出现在 `rows` 和返回值上的两处 `'a` 把它们联系起来。`route` 的借用仍可单独省略，它只需在比较时可用。`'a` 不会延长日志的存活时间。
- **能否找到？** `Some(&Record)` 代表借到一条记录，`None` 表示空切片或这个路由没有命中。文件错误早在上一层就已处理，进入 `slowest` 的记录全部有效。

对照 02 · minigrep 的 [`filter` 参数推导][p02-filter]。这里把字符串切片换成了记录引用，类型仍然要按 `Self::Item` 逐层代入。

| 位置 | 类型 | 原因 |
|---|---|---|
| `rows.iter()` 的元素 | `&Record` | 切片的共享迭代器借出元素 |
| `filter` 闭包中的 `row` | `&&Record` | 谓词接收 `&Self::Item`，判断后仍要把原元素交给下游 |
| `filter` 的输出元素 | `&Record` | 通过条件的仍是原元素 |
| `max_by_key` 闭包中的 `row` | `&&Record` | 取比较键时也只借用候选元素 |
| 比较键 `row.elapsed_ms` | `u64` | 字段访问会自动解引用，整数实现了 `Copy` |
| 最终结果 | `Option<&Record>` | 比较耗时，留下原来的记录引用，空迭代器则得到 `None` |

`|row| row.route.as_str() == route` 里，左侧的 `row` 是调用闭包时传入的参数，右侧的 `route` 来自外层函数。闭包只需读取它，因此可以借用这个环境。`row.route` 访问字段时自动解引用，`as_str()` 再把字段中的 `String` 借成 `&str`。这个过程无须为每条记录克隆查询词。

`filter` 会等下游来要下一条记录。`max_by_key` 开始消费时才会真正执行筛选，且无需先生成一个只含登录请求的向量。用下面的表追一次最终选择。它按输入顺序展示截至当行的最优结果。

| 读到的记录 | 路由是否匹配 | 当前最慢的登录请求 |
|---|---|---|
| `a1`，24 毫秒 | 是 | `a1` |
| `b2`，870 毫秒 | 否，属于 `/search` | `a1` |
| `c3`，312 毫秒 | 是 | `c3` |
| `d4`，312 毫秒 | 是 | `d4` |

最后一步依赖 [`Iterator::max_by_key`](https://doc.rust-lang.org/std/iter/trait.Iterator.html#method.max_by_key) 的并列规则。最大键相同时返回最后一项。保留下来的是整个请求的引用，所以输出时还知道请求 ID 和路由，不需要再按耗时查找一次。

<a id="fold"></a>

### 5. 见到 `map` 先看点号左边

在 `read_rows` 里，`map` 逐条转换日志，`map_err` 给错误加上位置。换成 `Option` 或 `Result`，同名方法的调用时机又有变化。表里的 `hit` 是刚才的 `Option<&Record>`，`parsed` 表示一次解析的 `Result<Record, E>`。各行单独看。

| 接收者和调用 | 闭包何时执行 | 结果 |
|---|---|---|
| `rows.iter().map(…)` | 下游索取元素时逐项调用 | 一个新的惰性迭代器 |
| `hit.map(…)` | `Some` 时立即调用一次 | 可从记录借出 ID，得到 `Option<&str>` |
| `parsed.map(…)` | `Ok` 时立即调用一次 | 可取出 `elapsed_ms`，得到 `Result<u64, E>` |
| `parsed.map_err(…)` | `Err` 时立即调用一次 | 保留 `Record`，替换错误类型 |
| `hit.and_then(…)` | `Some` 时立即调用一次，闭包自己也返回 `Option` | 两步都可能找不到内容，最后仍是一层 `Option` |

**接着读**　[22 · 拆开超时和业务失败两层 `Result`][p22-layers]

<a id="and-then"></a>

**如果只想知道编号里 `d` 后面的部分呢？** 找记录可能失败，去掉前缀也可能失败。下面把记录简化为 ID 文本，使两步的嵌套清晰可见。

```rust
let hit = Some("d4");
let nested = hit.map(|id| id.strip_prefix('d'));
assert_eq!(nested, Some(Some("4")));

let suffix = hit.and_then(|id| id.strip_prefix('d'));
assert_eq!(suffix, Some("4"));
assert_eq!(Some("c3").and_then(|id| id.strip_prefix('d')), None);

let parsed = "312".parse::<u64>();
assert_eq!(parsed.map(|ms| ms >= 300), Ok(true));
```

若想区分“记录本来就没有”和“有记录，但 ID 没这个前缀”，保留两层 `Option` 有意义。只关心最终有没有后缀时，`and_then` 更直接。`Result::and_then` 也能串联两个可能失败的步骤，前一步成功才执行后一步，两步错误类型需要一致。`read_rows` 中读取和解析的底层错误不同，因此先后分别用 `map_err` 转成 `LoadError`。

**接着读**　[10 · 成功但没有输出用 `Ok(None)` 表示][p10-execute]

<a id="reduce"></a>

**另一个问题是登录请求一共用了多少毫秒。** `fold` 把初值和下一项交给闭包，每次把返回值作为下次的累加器。下面用元组保存路由和耗时，`.0` 和 `.1` 分别访问第一个和第二个字段。

```rust
let rows = [("/login", 24_u64), ("/search", 870), ("/login", 312), ("/login", 312)];
let total = rows.iter()
    .filter(|row| row.0 == "/login")
    .map(|row| row.1)
    .fold(0_u128, |sum, ms| sum + u128::from(ms));
assert_eq!(total, 648);
```

`filter` 和 `map` 等待下游驱动，`fold` 主动遍历。`map` 直接接收迭代器元素 `&(&str, u64)`，它无须再额外借用一层。`sum` 初始为 `0_u128`，依次变成 24、336、648。这里用较宽的整数累计 `u64` 耗时。没有命中时闭包一次也不会运行，结果就是初值 0。

**接着读**　[11 · 用 `Cell` 记录实际取过几项][p11-inspect]

<a id="capture-self"></a>

**闭包没有参数时还能用谁？** 假设报表优先采用调用者指定的阈值，否则用已有耗时中的最大值。下面的独立示例把这个选择写成方法。

```rust
struct Report {
    elapsed: Vec<u64>,
}

impl Report {
    fn default_limit(&self) -> u64 {
        self.elapsed.iter().copied().max().unwrap_or(0)
    }

    fn limit(&self, preferred: Option<u64>) -> u64 {
        preferred.unwrap_or_else(|| self.default_limit())
    }
}

let report = Report { elapsed: vec![24, 312, 312] };
assert_eq!(report.limit(Some(250)), 250);
assert_eq!(report.limit(None), 312);
```

`||` 中间没有参数。`self` 来自周围的方法，类型是 `&Report`。闭包只需借用环境来调用 `&self` 方法。`Some(250)` 时 `unwrap_or_else` 直接返回 250，只有 `None` 才会扫描耗时。换成 `preferred.unwrap_or(self.default_limit())`，实参会在调用 `unwrap_or` 前就求值，已有阈值时也会遍历一遍向量。

**对照阅读**　[02 · 从 `Item = &str` 推出 `&&str`][p02-filter] · [06 · 按值捕获也可能实现 `Fn`][p06-capture]

<a id="output"></a><a id="p05-output"></a>

### 6. 最后一行 JSON 和三类错误

`serde_json::to_writer(&mut out, &hit)` 调用时，`hit` 是 `Option<&Record>`。`serde` 已经为 `Option` 和对可序列化数据的引用提供实现。`Some` 中的记录会按字段写成一个 JSON 对象，`None` 会写成 `null`。这里没有克隆记录，也不用先构造一个保存整段 JSON 的 `String`。

`to_writer` 按值接收一个实现 `Write` 的写入器。`&mut out` 本身也能充当写入器，因此这次调用只借用 `out`。之后还能用 `writeln!(out)?` 补换行，再用 `out.flush()?` 检查缓冲数据是否成功交给底层写入器。写入途中失败时，之前已写出去的字节可能仍然可见。

`run` 的返回值是 `Result<(), Box<dyn Error>>`。不同步骤的错误都实现标准库的 `Error` trait。`Box` 负责拥有具体错误，`dyn Error` 让调用者通过共同接口处理不同类型。对照 [06 · 把不同类型的闭包装进同一条队列][p06-job]，看换成 `dyn FnOnce()` 后怎样取出任务并调用。

| 失败位置 | 原始错误 | 何处补充信息 |
|---|---|---|
| 打开、读行、解析 | `io::Error` 或 `serde_json::Error` | `input.rs` 的 `map_err` 加入路径和可用的行号，生成 `LoadError` |
| 编码和向写入器发送 JSON | `serde_json::Error` | `to_writer` 报告编码问题或底层写入错误 |
| 补换行、刷新 | `io::Error` | `Write` 的方法直接返回错误 |

以 `let rows = input::load(&path)?;` 为例，在这个普通的 `Result` 返回函数里，可以把 `?` 理解成以下分支。片段沿用 `run` 里的变量和返回类型。

```text
let rows = match input::load(&path) {
    Ok(value) => value,
    Err(error) => return Err(From::from(error)),
};
```

成功分支给出 `Vec<Record>`。失败分支通过 `From` 把 `LoadError` 转成调用者需要的 `Box<dyn Error>`，然后离开 `run`。通用转换只看得到错误值，无法凭空补出日志路径和行号。这就是为什么要在知道现场信息的地方先用 `map_err`。

最后回到 `main`。`eprintln!("slowlog: {error}")` 使用 `Display` 的可读描述。`LoadError::source` 还允许程序取回底层错误。它的 `Option<&(dyn Error + 'static)>` 中，外层引用的有效期由 `&self` 推断，里面的 `'static` 约束具体错误类型。它没有承诺调用者可以在 `LoadError` 销毁后继续使用这份借用。

**接着读**　[10 · 缺少分隔符和写入空串的区别][p10-split] · [13 · 字段切片怎样写成 JSON][p13-fields-json] · [13 · 用 `&mut *out` 临时借出写入器][p13-reborrow] · [14 · 编译期和运行期的问号各自返回给谁][p14-error-stages]

<a id="testing"></a>

### 测试为什么有的写在源文件里，有的放在 tests 目录？

| 入口 | 能直接访问什么 | 本例检查什么 |
|---|---|---|
| `src/input.rs` 的 `#[cfg(test)] mod tests` | `super` 指父模块 `input`，`use super::*` 引入其中可见的名字，包括私有函数 | 给 `read_rows` 传字节切片，区分读行时的编码错误和随后解析 JSON 的错误 |
| `src/main.rs` 的同名子模块 | 这里 `super` 指根模块，可直接调用私有的 `run` | 传入长度为零的可写字节切片，迫使 JSON 写入失败，再核对错误类型 |
| [`tests/cli.rs`](https://github.com/jichen2002/rust-by-reading/blob/master/projects/05-slowlog/tests/cli.rs) | 由 Cargo 单独编译，无法用 `super` 进入被测程序。沿用 [01 的进程测试][p01-process-test] | 参数不全时由 clap 退出，状态码为 2。参数齐全但文件打不开时进入 `run`，状态码为 1 |

`#[cfg(test)]` 在编译时决定是否包含这个模块，`#[test]` 则标记测试框架要运行的函数。两者分工不同。再看 `input.rs` 中的原始字符串。普通字符串里的双引号要转义，原始字符串用带 `#` 的分隔符把 JSON 的引号留在文本里。反斜杠也会原样保留。

```rust
let escaped = "{\"id\":\"a\"}";
let raw = r#"{"id":"a"}"#;
assert_eq!(escaped, raw);
assert_eq!(r"\n".len(), 2);
assert_eq!("\n".len(), 1);
```

字面量的写法只影响 Rust 如何构造字符串。传入 `parse_line` 时，两种写法交出的字节相同，示例里的 JSON 都缺少 `route` 和 `elapsed_ms`，仍会被拒绝。

**回看**　[02 · 内容一样，怎么确认切片来自原文][p02-tests] · [04 · 让刷新失败，观察错误能否传出][p04-io-test]

**接着读**　[08 · 让日志目录活过三次服务启动][p08-restart-test]

### 核对依据

- [Cargo 的 feature](https://doc.rust-lang.org/cargo/reference/features.html) · [clap 的派生宏与子命令](https://docs.rs/clap/latest/clap/_derive/_tutorial/index.html#subcommands) · [serde 的派生宏](https://serde.rs/derive.html)
- [`serde_json::from_str`](https://docs.rs/serde_json/latest/serde_json/fn.from_str.html) · [`serde_json::to_writer`](https://docs.rs/serde_json/latest/serde_json/fn.to_writer.html) · [`BufRead::lines`](https://doc.rust-lang.org/std/io/trait.BufRead.html#method.lines)
- [`Result` 与收集迭代器](https://doc.rust-lang.org/std/result/#collecting-into-result) · [`Option::and_then`](https://doc.rust-lang.org/std/option/enum.Option.html#method.and_then) · [`Iterator::fold`](https://doc.rust-lang.org/std/iter/trait.Iterator.html#method.fold) · [`Error::source`](https://doc.rust-lang.org/std/error/trait.Error.html#method.source)

[lookup]: ../../READING.md#lookup
[p01-notation]: ../01-textstat/GUIDE.md#notation
[p01-process-test]: ../01-textstat/GUIDE.md#process-test
[p02-cli]: ../02-minigrep/GUIDE.md#cli
[p02-filter]: ../02-minigrep/GUIDE.md#filter
[p02-tests]: ../02-minigrep/GUIDE.md#tests
[p03-error]: ../03-spanfmt/GUIDE.md#error
[p03-inference]: ../03-spanfmt/GUIDE.md#inference
[p03-parse]: ../03-spanfmt/GUIDE.md#parse
[p04-io-test]: ../04-tail/GUIDE.md#io-test
[p06-capture]: ../06-pargrep/GUIDE.md#capture
[p06-job]: ../06-pargrep/GUIDE.md#job
[p07-cli]: ../07-httpcheck/GUIDE.md#cli
[p08-read-limit]: ../08-kvserve/GUIDE.md#read-limit
[p08-restart-test]: ../08-kvserve/GUIDE.md#restart-test
[p09-capacity]: ../09-lru-cache/GUIDE.md#capacity
[p10-execute]: ../10-treefs/GUIDE.md#execute
[p10-split]: ../10-treefs/GUIDE.md#split
[p11-inspect]: ../11-iterkit/GUIDE.md#inspect
[p11-parse-item]: ../11-iterkit/GUIDE.md#parse-item
[p13-expand]: ../13-logmacro/GUIDE.md#expand
[p13-fields-json]: ../13-logmacro/GUIDE.md#fields-json
[p13-reborrow]: ../13-logmacro/GUIDE.md#reborrow
[p14-call]: ../14-derive-builder/GUIDE.md#call
[p14-error-stages]: ../14-derive-builder/GUIDE.md#error-stages
[p21-future]: ../21-mini-runtime/GUIDE.md#future
[p22-layers]: ../22-mini-service/GUIDE.md#layers
[r-closures]: ../../READING.md#r-closures
[r-errors]: ../../READING.md#r-errors
[r-macros]: ../../READING.md#r-macros
[r-tests]: ../../READING.md#r-tests
