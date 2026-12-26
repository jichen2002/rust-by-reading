# 03 · spanfmt　让时长接入 parse 与 Display

输入 `90s`，输出 `1m 30s`。沿着一次 `parse` 和一次格式化，找出谁决定成功值和错误类型。 [使用说明、输入样本与测试](https://github.com/jichen2002/rust-by-reading/tree/master/projects/03-spanfmt)

### [lib.rs](https://github.com/jichen2002/rust-by-reading/blob/master/projects/03-spanfmt/src/lib.rs)

```rust,no_run
{{#include ../projects/03-spanfmt/src/lib.rs}}
```

### [main.rs](https://github.com/jichen2002/rust-by-reading/blob/master/projects/03-spanfmt/src/main.rs)

```rust,ignore
{{#include ../projects/03-spanfmt/src/main.rs}}
```

{{#include links.md}}

{{#include ../projects/03-spanfmt/GUIDE.md}}
