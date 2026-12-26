# 21 · mini-runtime　让工作线程共享任务

如何窃取任务、防止重入、避免丢失唤醒并完成关闭？ [使用说明、输入样本与测试](https://github.com/jichen2002/rust-by-reading/tree/master/projects/21-mini-runtime)

{{#include links.md}}

{{#include ../projects/21-mini-runtime/GUIDE.md}}

## 对照完整源码

### [src/lib.rs](https://github.com/jichen2002/rust-by-reading/blob/master/projects/21-mini-runtime/src/lib.rs)

```rust,ignore
{{#include ../projects/21-mini-runtime/src/lib.rs}}
```

### [src/main.rs](https://github.com/jichen2002/rust-by-reading/blob/master/projects/21-mini-runtime/src/main.rs)

```rust,ignore
{{#include ../projects/21-mini-runtime/src/main.rs}}
```

### [src/tests.rs](https://github.com/jichen2002/rust-by-reading/blob/master/projects/21-mini-runtime/src/tests.rs)

```rust,ignore
{{#include ../projects/21-mini-runtime/src/tests.rs}}
```
