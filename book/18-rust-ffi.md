# 18 · rust-ffi　跨过 Rust 和 C 的边界

怎样约定 C ABI、缓冲区长度、生命周期和错误码，并验证两边一致？ [使用说明、输入样本与测试](https://github.com/jichen2002/rust-by-reading/tree/master/projects/18-rust-ffi)

{{#include links.md}}

{{#include ../projects/18-rust-ffi/GUIDE.md}}

## 对照完整源码

### [build.rs](https://github.com/jichen2002/rust-by-reading/blob/master/projects/18-rust-ffi/build.rs)

```rust,ignore
{{#include ../projects/18-rust-ffi/build.rs}}
```

### [c/measure.c](https://github.com/jichen2002/rust-by-reading/blob/master/projects/18-rust-ffi/c/measure.c)

```c
{{#include ../projects/18-rust-ffi/c/measure.c}}
```

### [c/measure.h](https://github.com/jichen2002/rust-by-reading/blob/master/projects/18-rust-ffi/c/measure.h)

```c
{{#include ../projects/18-rust-ffi/c/measure.h}}
```

### [src/lib.rs](https://github.com/jichen2002/rust-by-reading/blob/master/projects/18-rust-ffi/src/lib.rs)

```rust,ignore
{{#include ../projects/18-rust-ffi/src/lib.rs}}
```

### [src/main.rs](https://github.com/jichen2002/rust-by-reading/blob/master/projects/18-rust-ffi/src/main.rs)

```rust,ignore
{{#include ../projects/18-rust-ffi/src/main.rs}}
```
