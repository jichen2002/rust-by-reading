# 15 · mini-vec　撤销一行时，谁来释放字符串？

这是一个带撤销功能的逐行编辑器。它用手写的 `MiniVec<String>` 保存草稿，通过很小的安全接口演示动态数组怎样分配、移动元素和析构。

[精读数组实现](src/lib.rs) · [命令行入口](src/main.rs) · [导读](GUIDE.md) · [命令行测试](tests/cli.rs)

**跨篇阅读**　[内存与 FFI](../../READING.md#r-memory) · [知识速查](../../READING.md#lookup)

## 看一次实际编辑

从仓库根目录运行。程序从标准输入读到 EOF 后输出最终草稿。

```sh
cargo run -q -p mini-vec < projects/15-mini-vec/fixtures/draft.txt
```

[draft.txt](fixtures/draft.txt) 中的指令如下。

```text
add 标题
add 草稿
add 第三行
undo
undo
add 正文
```

第三次追加触发扩容，接着撤销两次。最终标准输出如下，正常退出。

```text
标题
正文
```

`add ` 后的内容按原样保留，可以是空字符串。`undo` 撤销最后一条仍保留的内容。每行只接受一条指令，空行和其他命令无效。空输入成功且无输出。

```sh
cargo run -q -p mini-vec < projects/15-mini-vec/fixtures/invalid.txt
```

[invalid.txt](fixtures/invalid.txt) 连续撤销两次，仅有的一行已在第一次撤销时移除。标准输出为空，标准错误含“第 3 行指令无效或无法撤销”，进程失败退出。非 UTF-8 输入、读取或写入失败也会返回错误。写出过程中失败可能留下部分内容。

## 阅读顺序

1. [有效前缀和所有权](GUIDE.md#invariant)　区分容量与元素个数，解释 [`NonNull<T>`、`PhantomData<T>`](GUIDE.md#marker)。
2. [申请新布局](GUIDE.md#allocation)　跟随 1、2、4 个槽的变化，核对布局、对齐和溢出检查。
3. [逐处审计 unsafe](GUIDE.md#unsafe)　`write`、`read` 和[借出切片](GUIDE.md#slice)各要求哪些前提？
4. [释放与零大小类型](GUIDE.md#drop)　元素析构和内存回收为什么分开？没有存储字节的元素也要析构吗？

运行 `cargo test -p mini-vec --locked`。测试覆盖非复制类型的移出、对齐、溢出、零大小类型和析构展开。用例只能验证选定路径，每个 `unsafe` 块旁的安全条件仍须逐条核对。

若已安装带 Miri 组件的 nightly 工具链，还可以运行 `cargo +nightly miri test --locked -p mini-vec --lib`。Miri 会逐步解释执行这些单元测试，检查所走路径上是否有越界访问、读取未初始化数据等未定义行为。普通编译和阅读均无需安装 nightly。

本例只提供新建、追加、弹出和共享切片，保留全部未撤销文本。容量溢出会 panic，实际分配失败由标准库分配错误处理函数接管。没有实现收缩、插入、可变切片、跨线程传递或自定义分配器。实际业务应优先选用标准库的 `Vec<T>`。
