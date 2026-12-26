# 02 · minigrep　同一份日志，三种搜索写法

给定一个查询词和一份 UTF-8 文件，按原顺序输出包含它的完整行。三种实现遵守同一套匹配规则，差别在于**谁驱动遍历、什么时候得到第一行、查完以后谁还需要查询词**。

[三种实现并排看](src/lib.rs) · [中文导读](GUIDE.md) · [命令行入口](src/main.rs) · [借用测试](tests/borrows.rs) · [命令行测试](tests/cli.rs)

**跨篇阅读**　[借用与所有权](../../READING.md#r-values) · [生命周期](../../READING.md#r-lifetime) · [惰性迭代](../../READING.md#r-iter) · [闭包捕获](../../READING.md#r-closures) · [测试与边界](../../READING.md#r-tests) · [知识速查](../../READING.md#lookup)

## 一次查询

[requests.txt](fixtures/requests.txt) 是一份四行日志。

```text
INFO ready
ERROR 登录超时
WARN retry
ERROR storage full
```

在仓库根目录运行下列命令。`--` 后面的内容交给程序，最后一个参数选择实现。省略该参数时使用 `lazy`。

```sh
cargo run -q -p minigrep -- ERROR projects/02-minigrep/fixtures/requests.txt loop
cargo run -q -p minigrep -- ERROR projects/02-minigrep/fixtures/requests.txt iter
cargo run -q -p minigrep -- ERROR projects/02-minigrep/fixtures/requests.txt lazy
```

每次的标准输出都相同。

```text
ERROR 登录超时
ERROR storage full
```

## 三种实现如何选择

| 模式 | 搜索函数 | 什么时候筛选 | 函数返回时拿到什么 |
|---|---|---|---|
| `loop` | `find_loop` | 函数内逐行判断，用 `push` 保存命中行 | 装有两条行切片的 `Vec` |
| `iter` | `find_iter` | `filter` 描述条件，`collect` 在函数返回前驱动遍历 | 同样的 `Vec` |
| `lazy` | `find_lazy` | 调用者每次索取下一条结果时继续搜索 | 还可以继续筛选的迭代器 |

需要随机访问结果或多次浏览命中行时，向量很方便。只按顺序写出、只想取第一条时，迭代器可以免去结果向量。本项目的命令行会输出所有命中行。三种模式都先用 `fs::read_to_string` 读完整个文件，惰性版延迟的是筛选，文件本身仍占用内存。

## 参数和边界

`minigrep <查询词> <文件路径> [loop|iter|lazy]`

- 查询词按**区分大小写的字面子串**处理。点号只匹配点号。含空格的查询词或路径请用 shell 引号包起来。
- 每个匹配行输出一次。两行内容相同则保留两行。同一行内出现多次只输出一行。
- 沿用 [str::lines](https://doc.rust-lang.org/std/primitive.str.html#method.lines) 的行边界。输入的 LF 和 CRLF 都不属于行内容。输出每行补一个 LF，包括原来没有行尾换行的最后一行。
- 没有匹配时正常退出，标准输出为空。空查询词 `''` 匹配所有实际行，包括空行。空文件没有行。
- 缺少或多传参数、查询词无法转换为 UTF-8、模式无效，会给出用法并失败退出。路径按操作系统原生格式传入。文件打开、读取或解码失败时不会输出部分匹配。写入失败也会返回错误，之前已经写出的行可能已经可见。

| 省略模式时的示例参数 | 对样例日志的结果 |
|---|---|
| `超时` | 只输出 `ERROR 登录超时` |
| `'storage full'` | 只输出 `ERROR storage full` |
| `error` | 无匹配，成功退出 |
| `''` | 原顺序输出全部四行 |

## 源码阅读顺序

1. [先看循环与函数签名](GUIDE.md#borrow)。向量归调用者所有，里面的行归谁所有？[最后一次使用结果](GUIDE.md#last-use)之后，何时可以释放原文？
2. [把循环改写为迭代器链](GUIDE.md#filter)。为什么闭包参数是 `&&str`？为什么向量里只有一层引用？
3. [去掉 collect](GUIDE.md#lazy)。`move`、`use<'text, 'query>`、`Item = &'text str` 各决定了什么？[只调用一次 `next`](GUIDE.md#fn-traits) 时，闭包执行了几次？
4. [把 next 移过一个右花括号](GUIDE.md#scope)。同样的原文、查询词和返回类型，哪一次借用无法通过编译？
5. [回到命令行](GUIDE.md#cli)。两个向量和一种没有写出具体名字的迭代器，怎样共用同一个输出函数？

运行 `cargo test -p minigrep --locked` 可同时验证命令行行为、借用关系和库文档中的正反例。标有 `compile_fail` 的反例直接由编译器核对，无须手动改代码。
