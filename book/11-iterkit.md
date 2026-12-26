# 11 · iterkit　从累积计数读出增量

`next` 何时推进上游？停止迭代会不会提前读到后面的错误？ [使用说明、输入样本与测试](https://github.com/jichen2002/rust-by-reading/tree/master/projects/11-iterkit)

{{#include links.md}}

{{#include ../projects/11-iterkit/GUIDE.md}}

## 对照完整源码

### [src/lib.rs](https://github.com/jichen2002/rust-by-reading/blob/master/projects/11-iterkit/src/lib.rs)

```rust,ignore
{{#include ../projects/11-iterkit/src/lib.rs}}
```

### [src/main.rs](https://github.com/jichen2002/rust-by-reading/blob/master/projects/11-iterkit/src/main.rs)

```rust,ignore
{{#include ../projects/11-iterkit/src/main.rs}}
```
