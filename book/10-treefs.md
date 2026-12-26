# 10 · treefs　谁拥有树中的目录

如何让子目录找到父目录，又不让两者互相阻止释放？ [使用说明、输入样本与测试](https://github.com/jichen2002/rust-by-reading/tree/master/projects/10-treefs)

{{#include links.md}}

{{#include ../projects/10-treefs/GUIDE.md}}

## 对照完整源码

### [src/main.rs](https://github.com/jichen2002/rust-by-reading/blob/master/projects/10-treefs/src/main.rs)

```rust,ignore
{{#include ../projects/10-treefs/src/main.rs}}
```

### [src/tree.rs](https://github.com/jichen2002/rust-by-reading/blob/master/projects/10-treefs/src/tree.rs)

```rust,ignore
{{#include ../projects/10-treefs/src/tree.rs}}
```
