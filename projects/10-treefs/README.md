# 10 · treefs　孩子为什么不能拥有父目录？

从一份命令记录重建一棵内存目录树。`cd` 只切换当前目录句柄，回到父目录后，刚刚写入的文件仍留在原来的节点中。程序只读取脚本，脚本中的命令不会修改磁盘。

[目录树](src/tree.rs) · [入口](src/main.rs) · [中文导读](GUIDE.md) · [命令行测试](tests/cli.rs)

**跨篇阅读**　[错误与短路](../../READING.md#r-errors) · [守卫与析构](../../READING.md#r-guards) · [知识速查](../../READING.md#lookup)

## 一次会话

在仓库根目录运行。

```sh
cargo run -q -p treefs -- projects/10-treefs/fixtures/session.txt
```

[输入](fixtures/session.txt) 先创建目录，再进入它、写文件并查询。

```text
mkdir notes
cd notes
write todo 阅读 Rust
mkdir archive
pwd
ls
cat todo
cd ..
pwd
ls
```

[标准输出](fixtures/output.txt) 按查询顺序逐行写出。`ls` 以名称排序，`archive` 虽然后创建，仍然排在 `todo` 前面。

```text
/notes
archive todo
阅读 Rust
/
notes
```

## 命令约定

| 命令 | 行为 |
|---|---|
| `mkdir NAME`、`write NAME TEXT` | 新建空目录或单行文本文件。同一目录不允许重名，不覆盖旧文件 |
| `cd NAME`、`cd ..`、`cd /` | 进入直接子目录、上一级或根目录。在根目录向上仍留在根 |
| `pwd`、`ls`、`cat NAME` | 输出绝对路径、以空格分隔的子项名称、文件内容。空目录的 `ls` 输出一个换行 |

只接受一份 UTF-8 脚本。空行跳过，用一个 ASCII 空格分隔命令和参数。名称不得为空、含空白或斜杠，也不能是 `.`、`..`。`write` 第二个分隔空格之后原样保留，可为空。每次从空树开始，没有多段相对路径、删除、权限或持久化。

[错误样本](fixtures/bad.txt) 试图读取一个目录，标准错误为 `treefs: 第 3 行，notes 不是文件`，退出码为 1。参数、读取和命令失败均不输出部分结果。输出设备出错前写出的字节可能已经可见。正常完成退出码为 0。

## 阅读入口

[强引用与弱引用](GUIDE.md#owners) · [运行时借用](GUIDE.md#borrow) · [切换目录](GUIDE.md#walk) · [命令返回的两层结果](GUIDE.md#execute)

`cargo test --locked -p treefs` 会额外保留一个子节点再释放整棵树，验证弱引用确实失效。
