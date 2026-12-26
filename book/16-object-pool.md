# 16 · object-pool　借出对象，离开时归还

守卫怎样借用池、解引用并在提前返回时归还对象？ [使用说明、输入样本与测试](https://github.com/jichen2002/rust-by-reading/tree/master/projects/16-object-pool)

{{#include links.md}}

{{#include ../projects/16-object-pool/GUIDE.md}}

## 对照完整源码

### [src/lib.rs](https://github.com/jichen2002/rust-by-reading/blob/master/projects/16-object-pool/src/lib.rs)

```rust,ignore
{{#include ../projects/16-object-pool/src/lib.rs}}
```

### [src/main.rs](https://github.com/jichen2002/rust-by-reading/blob/master/projects/16-object-pool/src/main.rs)

```rust,ignore
{{#include ../projects/16-object-pool/src/main.rs}}
```

### [src/query.rs](https://github.com/jichen2002/rust-by-reading/blob/master/projects/16-object-pool/src/query.rs)

```rust,ignore
{{#include ../projects/16-object-pool/src/query.rs}}
```
