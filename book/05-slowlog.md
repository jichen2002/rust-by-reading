# 05 · slowlog　从 JSON 日志找出最慢请求

两次登录同样慢，程序保留最后一次。跟着一行 JSON 从解析走到查询，观察错误在哪里被保留。 [使用说明、输入样本与测试](https://github.com/jichen2002/rust-by-reading/tree/master/projects/05-slowlog)

{{#include links.md}}

{{#include ../projects/05-slowlog/GUIDE.md}}

## 对照完整源码

以下文件在同一个包中一起编译。可以按上面的调用路径查找函数，或点击文件名直接在 GitHub 中阅读。

### [main.rs](https://github.com/jichen2002/rust-by-reading/blob/master/projects/05-slowlog/src/main.rs)

```rust,ignore
{{#include ../projects/05-slowlog/src/main.rs}}
```

### [input.rs](https://github.com/jichen2002/rust-by-reading/blob/master/projects/05-slowlog/src/input.rs)

```rust,ignore
{{#include ../projects/05-slowlog/src/input.rs}}
```

### [query.rs](https://github.com/jichen2002/rust-by-reading/blob/master/projects/05-slowlog/src/query.rs)

```rust,ignore
{{#include ../projects/05-slowlog/src/query.rs}}
```
