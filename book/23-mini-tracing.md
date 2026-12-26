# 23 · mini-tracing　在异步任务之间传递上下文

如何只在轮询期间切换上下文？宏如何为异步调用加上追踪？ [使用说明、输入样本与测试](https://github.com/jichen2002/rust-by-reading/tree/master/projects/23-mini-tracing)

{{#include links.md}}

{{#include ../projects/23-mini-tracing/GUIDE.md}}

## 对照完整源码

### [macros/src/lib.rs](https://github.com/jichen2002/rust-by-reading/blob/master/projects/23-mini-tracing/macros/src/lib.rs)

```rust,ignore
{{#include ../projects/23-mini-tracing/macros/src/lib.rs}}
```

### [src/lib.rs](https://github.com/jichen2002/rust-by-reading/blob/master/projects/23-mini-tracing/src/lib.rs)

```rust,ignore
{{#include ../projects/23-mini-tracing/src/lib.rs}}
```

### [src/main.rs](https://github.com/jichen2002/rust-by-reading/blob/master/projects/23-mini-tracing/src/main.rs)

```rust,ignore
{{#include ../projects/23-mini-tracing/src/main.rs}}
```
