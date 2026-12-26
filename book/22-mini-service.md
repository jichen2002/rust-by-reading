# 22 · mini-service　跨过 await 的中间件

处理函数返回的 Future 可以借谁？泛型和动态分发如何表达这种关系？ [使用说明、输入样本与测试](https://github.com/jichen2002/rust-by-reading/tree/master/projects/22-mini-service)

{{#include links.md}}

{{#include ../projects/22-mini-service/GUIDE.md}}

## 对照完整源码

### [src/catalog.rs](https://github.com/jichen2002/rust-by-reading/blob/master/projects/22-mini-service/src/catalog.rs)

```rust,ignore
{{#include ../projects/22-mini-service/src/catalog.rs}}
```

### [src/main.rs](https://github.com/jichen2002/rust-by-reading/blob/master/projects/22-mini-service/src/main.rs)

```rust,ignore
{{#include ../projects/22-mini-service/src/main.rs}}
```

### [src/service.rs](https://github.com/jichen2002/rust-by-reading/blob/master/projects/22-mini-service/src/service.rs)

```rust,ignore
{{#include ../projects/22-mini-service/src/service.rs}}
```
