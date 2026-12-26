# 14 · derive-builder　让编译器生成构造器

派生宏如何读取字段、解释辅助属性并生成保留泛型约束的实现？ [使用说明、输入样本与测试](https://github.com/jichen2002/rust-by-reading/tree/master/projects/14-derive-builder)

{{#include links.md}}

{{#include ../projects/14-derive-builder/GUIDE.md}}

## 对照完整源码

### [builder-macro/src/lib.rs](https://github.com/jichen2002/rust-by-reading/blob/master/projects/14-derive-builder/builder-macro/src/lib.rs)

```rust,ignore
{{#include ../projects/14-derive-builder/builder-macro/src/lib.rs}}
```

### [src/expanded.rs](https://github.com/jichen2002/rust-by-reading/blob/master/projects/14-derive-builder/src/expanded.rs)

```rust,ignore
{{#include ../projects/14-derive-builder/src/expanded.rs}}
```

### [src/jobs.rs](https://github.com/jichen2002/rust-by-reading/blob/master/projects/14-derive-builder/src/jobs.rs)

```rust,ignore
{{#include ../projects/14-derive-builder/src/jobs.rs}}
```

### [src/main.rs](https://github.com/jichen2002/rust-by-reading/blob/master/projects/14-derive-builder/src/main.rs)

```rust,ignore
{{#include ../projects/14-derive-builder/src/main.rs}}
```
