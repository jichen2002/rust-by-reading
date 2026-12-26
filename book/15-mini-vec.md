# 15 · mini-vec　管理一段连续内存

哪些槽位保存了有效的 T？扩容、零大小类型和析构需要守住什么条件？ [使用说明、输入样本与测试](https://github.com/jichen2002/rust-by-reading/tree/master/projects/15-mini-vec)

{{#include links.md}}

{{#include ../projects/15-mini-vec/GUIDE.md}}

## 对照完整源码

### [src/lib.rs](https://github.com/jichen2002/rust-by-reading/blob/master/projects/15-mini-vec/src/lib.rs)

```rust,ignore
{{#include ../projects/15-mini-vec/src/lib.rs}}
```

### [src/main.rs](https://github.com/jichen2002/rust-by-reading/blob/master/projects/15-mini-vec/src/main.rs)

```rust,ignore
{{#include ../projects/15-mini-vec/src/main.rs}}
```
