# 19 · mini-executor　从唤醒到下一次轮询

谁负责轮询 Future，`Pending` 之后又是谁把任务送回队列？ [使用说明、输入样本与测试](https://github.com/jichen2002/rust-by-reading/tree/master/projects/19-mini-executor)

{{#include links.md}}

{{#include ../projects/19-mini-executor/GUIDE.md}}

## 对照完整源码

### [src/lib.rs](https://github.com/jichen2002/rust-by-reading/blob/master/projects/19-mini-executor/src/lib.rs)

```rust,ignore
{{#include ../projects/19-mini-executor/src/lib.rs}}
```

### [src/main.rs](https://github.com/jichen2002/rust-by-reading/blob/master/projects/19-mini-executor/src/main.rs)

```rust,ignore
{{#include ../projects/19-mini-executor/src/main.rs}}
```
