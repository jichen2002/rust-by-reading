# 目录

[阅读路径与知识索引](reading.md)

# 第一阶段　从八个应用读懂基础语法

- [textstat · 同一份文本，三项统计](01-textstat.md)
- [minigrep · 同一份日志，三种搜索写法](02-minigrep.md)
- [spanfmt · 让时长接入 parse 与 Display](03-spanfmt.md)
- [tail · 用泛型窗口保留最后 N 行](04-tail.md)
- [slowlog · 从 JSON 日志找出最慢请求](05-slowlog.md)
- [pargrep · 把搜索任务交给工作线程](06-pargrep.md)
- [httpcheck · 限制同时在途的 HTTP 请求](07-httpcheck.md)
- [kvserve · 一次写入，重启后还能读到吗？](08-kvserve.md)

# 第二阶段　从组件读懂 Rust 的抽象机制

- [lru-cache · 用借来的路径查路由](09-lru-cache.md)
- [treefs · 谁拥有树中的目录](10-treefs.md)
- [iterkit · 从累积计数读出增量](11-iterkit.md)
- [middleware · 组合请求处理流程](12-middleware.md)
- [logmacro · 从宏调用读到结构化日志](13-logmacro.md)
- [derive-builder · 让编译器生成构造器](14-derive-builder.md)
- [mini-vec · 管理一段连续内存](15-mini-vec.md)
- [object-pool · 借出对象，离开时归还](16-object-pool.md)
- [bounded-queue · 有界队列怎样协调生产与消费](17-bounded-queue.md)
- [rust-ffi · 跨过 Rust 和 C 的边界](18-rust-ffi.md)

# 第三阶段　从执行器读到异步服务

- [mini-executor · 从唤醒到下一次轮询](19-mini-executor.md)
- [mini-reactor · 等待套接字就绪](20-mini-reactor.md)
- [mini-runtime · 让工作线程共享任务](21-mini-runtime.md)
- [mini-service · 跨过 await 的中间件](22-mini-service.md)
- [mini-tracing · 在异步任务之间传递上下文](23-mini-tracing.md)
