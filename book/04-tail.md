# 04 · tail　用泛型窗口保留最后 N 行

管道中不断到来的行没有一份可永久借用的原文。先看窗口如何取得每行的所有权，再看它怎样把行借回去。 [使用说明、输入样本与测试](https://github.com/jichen2002/rust-by-reading/tree/master/projects/04-tail)

### [lib.rs](https://github.com/jichen2002/rust-by-reading/blob/master/projects/04-tail/src/lib.rs)

```rust,no_run
{{#include ../projects/04-tail/src/lib.rs}}
```

### [main.rs](https://github.com/jichen2002/rust-by-reading/blob/master/projects/04-tail/src/main.rs)

```rust,ignore
{{#include ../projects/04-tail/src/main.rs}}
```

{{#include links.md}}

{{#include ../projects/04-tail/GUIDE.md}}
