# 17 · bounded-queue　有界队列怎样协调生产与消费

线程间可见性由什么保证？队列满、空和关闭时会发生什么？ [使用说明、输入样本与测试](https://github.com/jichen2002/rust-by-reading/tree/master/projects/17-bounded-queue)

{{#include links.md}}

{{#include ../projects/17-bounded-queue/GUIDE.md}}

## 对照完整源码

### [src/lib.rs](https://github.com/jichen2002/rust-by-reading/blob/master/projects/17-bounded-queue/src/lib.rs)

```rust,ignore
{{#include ../projects/17-bounded-queue/src/lib.rs}}
```

### [src/main.rs](https://github.com/jichen2002/rust-by-reading/blob/master/projects/17-bounded-queue/src/main.rs)

```rust,ignore
{{#include ../projects/17-bounded-queue/src/main.rs}}
```
