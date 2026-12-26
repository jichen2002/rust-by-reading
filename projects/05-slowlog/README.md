# 05 · slowlog　从访问日志里找出最慢的请求

登录偶尔很慢，应该先查哪条请求的调用链？`slowlog` 从一份 NDJSON 日志里找出指定路由耗时最长的记录。并列时取文件中最后出现的那条。它给出可继续追踪的请求 ID，单凭耗时还无法判断原因。

[中文导读](GUIDE.md) · [参数和入口](src/main.rs) · [文件与错误](src/input.rs) · [记录与查询](src/query.rs) · [命令行测试](tests/cli.rs)

**跨篇阅读**　[错误与短路](../../READING.md#r-errors) · [闭包捕获](../../READING.md#r-closures) · [宏展开](../../READING.md#r-macros) · [测试与边界](../../READING.md#r-tests) · [知识速查](../../READING.md#lookup)

## 一次查询

[access.ndjson](fixtures/access.ndjson) 有四行，每行是一个独立的 JSON 对象。`elapsed_ms` 表示请求耗时，单位为毫秒。

```text
{"id":"a1","route":"/login","elapsed_ms":24}
{"id":"b2","route":"/search","elapsed_ms":870}
{"id":"c3","route":"/login","elapsed_ms":312}
{"id":"d4","route":"/login","elapsed_ms":312}
```

以下命令均在仓库根目录执行。第一次构建时 Cargo 会按仓库里的锁文件解析并获取依赖。`--` 后的参数交给 `slowlog`。

```sh
cargo run -q -p slowlog -- query projects/05-slowlog/fixtures/access.ndjson --route /login
```

标准输出只有这一行，标准错误为空，退出码为 0。

```json
{"id":"d4","route":"/login","elapsed_ms":312}
```

全表最慢的是 `b2`，但它属于 `/search`。登录请求里 `c3` 和 `d4` 的耗时同为 312 毫秒，文件中 `d4` 排在后面，所以返回它。这里的“最后”只看文件顺序。

```sh
cargo run -q -p slowlog -- query projects/05-slowlog/fixtures/access.ndjson --route /pay
```

没有命中的查询也成功退出，标准输出为一行 JSON。

```json
null
```

## 哪一行出了错？

[invalid.ndjson](fixtures/invalid.ndjson) 第 2 行的 `elapsed_ms` 写成了字符串 `"870"`。即使这条记录来自 `/search`，查询 `/login` 时也会失败。程序先检查整份日志，再筛选路由。

```sh
cargo run -q -p slowlog -- query projects/05-slowlog/fixtures/invalid.ndjson --route /login
```

退出码为 1，标准输出为空。当前依赖版本的标准错误如下。

```text
slowlog: projects/05-slowlog/fixtures/invalid.ndjson:2: 解析失败: invalid type: string "870", expected u64 at line 1 column 47
```

路径后的 `2` 是文件中的行号。`serde_json` 每次只解析一行，因此它报告的 `line 1 column 47` 位于这一次传入的 JSON 文本中。

## 参数与输入约定

`slowlog query <日志文件> --route <路由>`。用 `cargo run -q -p slowlog -- query --help` 查看参数说明。

- 输入为 UTF-8，按 LF 或 CRLF 分行，最后一行可以没有换行符。空文件合法，空白行会报错。一个对象不能跨行。
- `id`、`route` 必须是字符串。`elapsed_ms` 必须是 `u64` 可表示的非负整数。缺少字段、类型不符、超出范围或 JSON 格式错误都会终止加载。额外字段会被忽略，输出只含这三个字段。
- 路由按完整字符串精确匹配，区分大小写，`/login` 和 `/login/` 是不同的路由。输入路径按操作系统原生格式处理。
- 单次运行只打开一次文件，把所有解析后的记录保存在内存中，再按文件顺序扫描一次。适合可放入内存的离线日志。

| 情况 | 标准输出与标准错误 | 退出码 |
|---|---|---:|
| 有命中 | 输出一个 JSON 对象和换行 | 0 |
| 空文件或无命中 | 输出 `null` 和换行 | 0 |
| 打开、读取或解析失败 | 标准输出为空。标准错误报告路径和原因，能定位行时带上行号 | 1 |
| 编码或输出失败 | 在标准错误中报告原因，此前写出的内容可能已可见 | 1 |
| 缺少必需参数或参数不合法 | `clap` 提示用法，程序不会打开文件 | 2 |

## 源码阅读顺序

1. [从依赖到派生宏](GUIDE.md#derive)　对照 [Cargo.toml](Cargo.toml)、`Cli` 和 `Record`，分清 `clap`、`serde`、`serde_json` 的职责。
2. [解析一行](GUIDE.md#parse)　`from_str` 怎么知道要构造哪种类型？[`?` 在闭包里会从哪里返回](GUIDE.md#map)？
3. [传播首个错误](GUIDE.md#collect)　对照 `collect`、`filter_map`，观察一个坏字段怎样影响整次查询。
4. [选出原记录](GUIDE.md#query)　`filter` 和 `max_by_key` 的闭包为什么都接收 `&&Record`？返回值借用了谁？
5. [读懂同名方法与闭包](GUIDE.md#fold)　对照 `map`、[`and_then`](GUIDE.md#and-then)、[`fold`](GUIDE.md#reduce) 和[捕获 `self` 的零参数闭包](GUIDE.md#capture-self)。
6. [写出答案](GUIDE.md#output)　`Option<&Record>` 怎样编码为 JSON？三种来源的错误怎样到达入口？

在仓库根目录运行 `cargo test -p slowlog --locked`，可以同时验证文件解析、查询借用、输出失败和命令行退出状态。
