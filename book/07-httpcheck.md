# 07 · httpcheck　限制同时在途的 HTTP 请求

同一批检查中，有请求成功、有服务返回 503，还有请求等到超时。沿着一个 Future 看任务何时让出执行权。 [使用说明、输入样本与测试](https://github.com/jichen2002/rust-by-reading/tree/master/projects/07-httpcheck)

{{#include links.md}}

{{#include ../projects/07-httpcheck/GUIDE.md}}

## 对照完整源码

以下文件在同一个包中一起编译。可以按上面的调用路径查找函数，或点击文件名直接在 GitHub 中阅读。

### [probe.rs](https://github.com/jichen2002/rust-by-reading/blob/master/projects/07-httpcheck/src/probe.rs)

```rust,ignore
{{#include ../projects/07-httpcheck/src/probe.rs}}
```

### [lib.rs](https://github.com/jichen2002/rust-by-reading/blob/master/projects/07-httpcheck/src/lib.rs)

```rust,ignore
{{#include ../projects/07-httpcheck/src/lib.rs}}
```

### [config.rs](https://github.com/jichen2002/rust-by-reading/blob/master/projects/07-httpcheck/src/config.rs)

```rust,ignore
{{#include ../projects/07-httpcheck/src/config.rs}}
```

### [main.rs](https://github.com/jichen2002/rust-by-reading/blob/master/projects/07-httpcheck/src/main.rs)

```rust,ignore
{{#include ../projects/07-httpcheck/src/main.rs}}
```

### [examples/local_service.rs](https://github.com/jichen2002/rust-by-reading/blob/master/projects/07-httpcheck/examples/local_service.rs)

同一包中的独立示例提供 200、503 和延迟响应，配合 `fixtures/services.json` 使用。

```rust,ignore
{{#include ../projects/07-httpcheck/examples/local_service.rs}}
```
