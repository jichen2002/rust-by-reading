# 14 · derive-builder　哪些方法是编译器替我们加上的？

输入一份待办清单。每行生成一条 `Job`，由 `#[derive(Builder)]` 生成的构建器检查必填字段，给可省略的紧急标记取默认值。沿着 `Job::builder()` 找定义时，可以同时对照下面三份可编译的源码。

| 从哪一面看 | 源码 | 观察点 |
|---|---|---|
| 调用前 | [jobs.rs](src/jobs.rs) | `Job<'a, T>` 只有三个字段，设置方法来自哪里 |
| 宏实现 | [builder-macro/src/lib.rs](builder-macro/src/lib.rs) | `syn` 读语法，`quote!` 根据字段列表生成代码 |
| 展开后 | [expanded.rs](src/expanded.rs) | 手写等价实现，测试核对真实宏的行为 |

**跨篇阅读**　[宏展开](../../READING.md#r-macros) · [知识速查](../../READING.md#lookup)

## 运行

在仓库根目录使用 [jobs.txt](fixtures/jobs.txt)。

```sh
cargo run -q -p derive-builder -- projects/14-derive-builder/fixtures/jobs.txt
```

```text
日报|整理日志
!支付|错误率上升
```

[标准输出](fixtures/output.txt) 为两行，退出码为 0。

```text
[普通] 日报 / 整理日志
[紧急] 支付 / 错误率上升
```

输入必须是一份 UTF-8 文件。按第一个 `|` 拆分标签和正文。标签最前面的一个 `!` 表示紧急，其余内容按原文保留，空白也算内容。空文件输出为空，空行缺少分隔符会报错。标签和正文都不能为空。

[bad.txt](fixtures/bad.txt) 的第二行缺少正文。标准错误为 `derive-builder: 第 2 行，缺少字段 body`，退出码为 1。参数、读取或内容错误都不会留下部分报告。输出错误也以 1 退出，已写出的内容可能可见。

## 教学边界

这是仓库内自写的过程宏，支持具名字段、生命周期、类型参数、常量参数和普通 `where` 约束。字段上只能有一个 `#[builder(default)]`。调用同一设置方法两次时最后一次生效。字段名 `build` 与收尾方法冲突，会报告编译错误。

宏要求生成的 `类型名Builder`、原类型的 `builder()` 没有同名定义。它按原样复制类型和约束，不改写里面的 `Self`，也不支持修改设置方法名、自动拆解 `Option` 或自定义默认值表达式。适合独立字段类型与约束明确的小型结构体。

[中文导读](GUIDE.md) 从[调用](GUIDE.md#call) 经[词法单元与属性](GUIDE.md#tokens)、[泛型](GUIDE.md#generics) 走到[展开对照](GUIDE.md#expanded)。`cargo test --locked -p derive-builder -p builder-macro` 同时检查程序、宏自身的诊断和两条编译失败用例。
