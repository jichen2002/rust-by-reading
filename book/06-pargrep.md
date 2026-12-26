# 06 · pargrep　把搜索任务交给工作线程

两个工作线程抢到任务的次序可以变化，文件的输出顺序仍然固定。跟着一条任务看它带走了什么，又带回来什么。 [使用说明、输入样本与测试](https://github.com/jichen2002/rust-by-reading/tree/master/projects/06-pargrep)

{{#include links.md}}

{{#include ../projects/06-pargrep/GUIDE.md}}

## 对照完整源码

以下文件在同一个包中一起编译。可以按上面的调用路径查找函数，或点击文件名直接在 GitHub 中阅读。

### [main.rs](https://github.com/jichen2002/rust-by-reading/blob/master/projects/06-pargrep/src/main.rs)

```rust,ignore
{{#include ../projects/06-pargrep/src/main.rs}}
```

### [pool.rs](https://github.com/jichen2002/rust-by-reading/blob/master/projects/06-pargrep/src/pool.rs)

```rust,ignore
{{#include ../projects/06-pargrep/src/pool.rs}}
```
