# 13 · logmacro　用声明宏记录命名字段

给一次请求写日志时，希望字段有名字、类型可以不同，还能加减字段。库提供 `event!` 宏和普通函数 `emit`，命令行用它们给耗时达到 500 毫秒的请求标出警告。

[宏与写入函数](src/lib.rs) · [调用处](src/main.rs) · [中文导读](GUIDE.md) · [展开对照测试](tests/events.rs)

**跨篇阅读**　[宏展开](../../READING.md#r-macros) · [知识速查](../../READING.md#lookup)

## 观察两条日志

从根目录执行 `cargo run -q -p logmacro < projects/13-logmacro/fixtures/access.txt`。[输入](fixtures/access.txt) 每行依次是路径和毫秒数。

```text
/login 24
/search 500
```

标准输出每行一条 JSON 数组，程序成功退出。

```json
["INFO","请求",[["route","/login"],["elapsed_ms","24"]]]
["WARN","慢请求",[["route","/search"],["elapsed_ms","500"]]]
```

数组三项分别为级别、消息、字段对列表。字段值经 `Display` 转为字符串。数组保留重复的字段名和原顺序。消息中的换行由 JSON 编码器转义。

## 失败和范围

- 路径不含空白，耗时须能解析为 `u64`。空行、额外字段、无效 UTF-8 或 IO 错误都会终止程序，之前写出的日志可能已经可见。
- 换用 [invalid.txt](fixtures/invalid.txt) 会以失败状态退出，标准错误包含 `第 1 行需要路径和毫秒数`，无标准输出。
- 调用宏时字段名必须是 Rust 标识符，值须实现 `Display`。写成 `"route" = path` 会在编译时失败。库文档包含这一反例。
- 本例演示结构化输出，没有异步写队列、文件轮转和日志过滤。字段会先格式化再编码，适合少量短字段。

从 [匹配器](GUIDE.md#match) 读到 [展开结果](GUIDE.md#expand)，再看 [宏卫生](GUIDE.md#hygiene)。运行 `cargo test -p logmacro --locked` 可核对无字段、尾逗号、求值次数、输出错误和命令行行为。
