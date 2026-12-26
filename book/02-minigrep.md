# 02 · minigrep　同一份日志，三种搜索写法

为什么已经取出的一行可以比查询词活得久？对照三份实现，看看谁在什么时候调用 `next`。 [使用说明、输入样本与测试](https://github.com/jichen2002/rust-by-reading/tree/master/projects/02-minigrep)

### [lib.rs](https://github.com/jichen2002/rust-by-reading/blob/master/projects/02-minigrep/src/lib.rs)

```rust,no_run
{{#include ../projects/02-minigrep/src/lib.rs}}
```

{{#include links.md}}

{{#include ../projects/02-minigrep/GUIDE.md}}

## [对照命令行入口 main.rs](https://github.com/jichen2002/rust-by-reading/blob/master/projects/02-minigrep/src/main.rs)

下面的入口使用同一包的搜索库，随 `cargo test -p minigrep` 一起编译。

```rust,ignore
{{#include ../projects/02-minigrep/src/main.rs}}
```
