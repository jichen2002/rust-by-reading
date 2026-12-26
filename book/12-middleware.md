# 12 · middleware　组合请求处理流程

请求类型、关联类型和 `for<'a>` 各由谁选择？怎样切换分发方式？ [使用说明、输入样本与测试](https://github.com/jichen2002/rust-by-reading/tree/master/projects/12-middleware)

{{#include links.md}}

{{#include ../projects/12-middleware/GUIDE.md}}

## 对照完整源码

### [src/lib.rs](https://github.com/jichen2002/rust-by-reading/blob/master/projects/12-middleware/src/lib.rs)

```rust,ignore
{{#include ../projects/12-middleware/src/lib.rs}}
```

### [src/main.rs](https://github.com/jichen2002/rust-by-reading/blob/master/projects/12-middleware/src/main.rs)

```rust,ignore
{{#include ../projects/12-middleware/src/main.rs}}
```
