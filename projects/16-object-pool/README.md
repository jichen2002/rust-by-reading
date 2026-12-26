# 16 · object-pool　提前返回时谁归还缓冲区？

把一份 `key=value` 参数文件编码成一行查询字符串。每一行同时借出两个 `String`，分别存放键和值的编码结果。合并后自动清空并归还，下一行可以复用已经分配的空间。

[对象池和 Guard](src/lib.rs) · [实际调用](src/query.rs) · [命令行入口](src/main.rs) · [中文导读](GUIDE.md) · [命令行测试](tests/cli.rs)

**跨篇阅读**　[生命周期](../../READING.md#r-lifetime) · [闭包捕获](../../READING.md#r-closures) · [守卫与析构](../../READING.md#r-guards) · [知识速查](../../READING.md#lookup)

## 一次编码

在仓库根目录运行。

```sh
cargo run -q -p object-pool -- projects/16-object-pool/fixtures/params.txt
```

[原始输入](fixtures/params.txt) 保留了重复的 `tag` 和一个空值。

```text
q=Rust 入门
tag=a&b
tag=C++
empty=
```

[标准输出](fixtures/output.txt) 只有一行，不带开头的问号。

```text
q=Rust%20%E5%85%A5%E9%97%A8&tag=a%26b&tag=C%2B%2B&empty=
```

## 输入和边界

- 只接受一份 UTF-8 文件。每行按第一个等号分隔，键不可为空，值可以为空。不去除首尾空白，重复键按原顺序保留。空文件没有输出，空行会报错。
- 键和值分别按 UTF-8 字节编码。ASCII 字母、数字和 `-._~` 原样输出。其他字节写为百分号和两位大写十六进制数。空格写成 `%20`，字面加号写成 `%2B`。输入按原文处理，已有的百分号也会被编码。
- [错误输入](fixtures/bad.txt) 的标准错误为 `object-pool: 第 2 行，缺少等号`。参数、读取或内容错误时没有部分输出，退出码为 1。输出设备失败也返回 1，已经写出的部分仍可能可见。成功返回 0。
- 对象池是单线程的。一次只保留两个临时缓冲区，整个输入和输出仍在内存中。真实应用也可以直接编码进最终字符串。本例分开准备键和值，方便观察两个守卫同时存活，以及提前返回时的资源归还。

## 阅读入口

[借出与耗尽](GUIDE.md#checkout) · [守卫生命周期](GUIDE.md#lifetime) · [解引用](GUIDE.md#deref) · [RAII 与提前返回](GUIDE.md#drop)

运行 `cargo test --locked -p object-pool`。测试专门用只有一个缓冲区的池处理一条参数，验证第二次申请失败后，输出未被修改且第一个对象已自动归还。
