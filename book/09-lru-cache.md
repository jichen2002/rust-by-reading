# 09 · lru-cache　用借来的路径查路由

为什么用 `&str` 就能查 `String` 键？哪些方法才需要 `K: Clone`？ [使用说明、输入样本与测试](https://github.com/jichen2002/rust-by-reading/tree/master/projects/09-lru-cache)

{{#include links.md}}

{{#include ../projects/09-lru-cache/GUIDE.md}}

## 对照完整源码

### [src/lib.rs](https://github.com/jichen2002/rust-by-reading/blob/master/projects/09-lru-cache/src/lib.rs)

```rust,ignore
{{#include ../projects/09-lru-cache/src/lib.rs}}
```

### [src/main.rs](https://github.com/jichen2002/rust-by-reading/blob/master/projects/09-lru-cache/src/main.rs)

```rust,ignore
{{#include ../projects/09-lru-cache/src/main.rs}}
```
