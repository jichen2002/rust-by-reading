# 08 · kvserve　一次写入，重启后还能读到吗？

客户端写入一个键，服务器重启后还能读到它。跟着这次请求，看看哪些步骤在异步任务上完成，哪些由存储线程负责。 [使用说明、输入样本与测试](https://github.com/jichen2002/rust-by-reading/tree/master/projects/08-kvserve)

{{#include links.md}}

{{#include ../projects/08-kvserve/GUIDE.md}}

## 对照完整源码

以下文件在同一个包中一起编译。可以按上面的调用路径查找函数，或点击文件名直接在 GitHub 中阅读。

### [main.rs](https://github.com/jichen2002/rust-by-reading/blob/master/projects/08-kvserve/src/main.rs)

```rust,ignore
{{#include ../projects/08-kvserve/src/main.rs}}
```

### [lib.rs](https://github.com/jichen2002/rust-by-reading/blob/master/projects/08-kvserve/src/lib.rs)

```rust,ignore
{{#include ../projects/08-kvserve/src/lib.rs}}
```

### [web.rs](https://github.com/jichen2002/rust-by-reading/blob/master/projects/08-kvserve/src/web.rs)

```rust,ignore
{{#include ../projects/08-kvserve/src/web.rs}}
```

### [store.rs](https://github.com/jichen2002/rust-by-reading/blob/master/projects/08-kvserve/src/store.rs)

```rust,ignore
{{#include ../projects/08-kvserve/src/store.rs}}
```

### [journal.rs](https://github.com/jichen2002/rust-by-reading/blob/master/projects/08-kvserve/src/journal.rs)

```rust,ignore
{{#include ../projects/08-kvserve/src/journal.rs}}
```
