# 13 · logmacro　从宏调用读到结构化日志

匹配器怎样重复接收字段？`$crate`、宏卫生和表达式求值各保证什么？ [使用说明、输入样本与测试](https://github.com/jichen2002/rust-by-reading/tree/master/projects/13-logmacro)

{{#include links.md}}

{{#include ../projects/13-logmacro/GUIDE.md}}

## 对照完整源码

### [src/lib.rs](https://github.com/jichen2002/rust-by-reading/blob/master/projects/13-logmacro/src/lib.rs)

```rust,ignore
{{#include ../projects/13-logmacro/src/lib.rs}}
```

### [src/main.rs](https://github.com/jichen2002/rust-by-reading/blob/master/projects/13-logmacro/src/main.rs)

```rust,ignore
{{#include ../projects/13-logmacro/src/main.rs}}
```
