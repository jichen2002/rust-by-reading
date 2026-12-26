# 09 · lru-cache　用借来的路径查路由

模拟一个只能记住两条路由的缓存。当第三条路由写入时，淘汰距离上次使用最久的一条。命中和覆盖都算使用，未命中不会影响排序。

[缓存类型](src/lib.rs) · [命令行](src/main.rs) · [中文导读](GUIDE.md) · [边界测试](tests/cache.rs)

**跨篇阅读**　[错误与短路](../../READING.md#r-errors) · [泛型与关联类型](../../READING.md#r-types) · [知识速查](../../READING.md#lookup)

## 一次命中改变了谁被淘汰

从仓库根目录运行 `cargo run -q -p lru-cache -- 2 < projects/09-lru-cache/fixtures/routes.txt`。唯一参数是正整数容量。[六条命令](fixtures/routes.txt) 如下。

```text
PUT /login 10.0.0.1
PUT /cart 10.0.0.2
GET /login
PUT /pay 10.0.0.3
GET /cart
GET /pay
```

标准输出如下，标准错误为空，退出码为 0。

```text
OK
OK
HIT 10.0.0.1
EVICT /cart
MISS
HIT 10.0.0.3
```

第 3 行让 `/login` 回到队尾，所以第 4 行淘汰 `/cart`。如果覆盖已有键，同样返回 `OK`，不挤走其他键。输入按空白拆成 UTF-8 字段，键和值都只能占一个字段。程序不校验 IP，也不会真的访问这些地址。

## 失败和边界

把输入换成 [bad.txt](fixtures/bad.txt)，第一条查询已输出 `MISS`，第二行缺少值，标准错误包含 `第 2 行需要 GET 键 或 PUT 键 值`，进程失败退出。空行、多余参数、容量为零和无效 UTF-8 都会失败。空输入正常结束，无输出。每轮运行从空缓存开始，退出后不保留数据。

哈希表与双端队列各自持有一份键，值只存一份。命中要扫描队列，适合教学和小容量场景。这里的容量按条目计数。`cargo test -p lru-cache --locked` 还用字节数组切片查询，并验证值类型可以完全不实现 `Clone`。

[容量解析先丢掉了什么](GUIDE.md#capacity) · [约束应该放在哪里](GUIDE.md#bounds) · [为什么能用 str 查询](GUIDE.md#borrow) · [命中之后还能借谁](GUIDE.md#fields)
