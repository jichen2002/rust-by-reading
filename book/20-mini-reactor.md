# 20 · mini-reactor　等待套接字就绪

操作返回 WouldBlock 时如何等待就绪事件并唤醒 Future？ [使用说明、输入样本与测试](https://github.com/jichen2002/rust-by-reading/tree/master/projects/20-mini-reactor)

{{#include links.md}}

{{#include ../projects/20-mini-reactor/GUIDE.md}}

## 对照完整源码

### [src/echo.rs](https://github.com/jichen2002/rust-by-reading/blob/master/projects/20-mini-reactor/src/echo.rs)

```rust,ignore
{{#include ../projects/20-mini-reactor/src/echo.rs}}
```

### [src/lib.rs](https://github.com/jichen2002/rust-by-reading/blob/master/projects/20-mini-reactor/src/lib.rs)

```rust,ignore
{{#include ../projects/20-mini-reactor/src/lib.rs}}
```

### [src/main.rs](https://github.com/jichen2002/rust-by-reading/blob/master/projects/20-mini-reactor/src/main.rs)

```rust,ignore
{{#include ../projects/20-mini-reactor/src/main.rs}}
```
