## 跟着一次 GET 看泛型参数如何确定

**相关路线**　[错误与短路][r-errors] · [泛型与关联类型][r-types] · [符号与库速查][lookup]

[入口](https://github.com/jichen2002/rust-by-reading/blob/master/projects/09-lru-cache/src/main.rs) 先从标准输入读入两条路由。`line` 是本轮拥有的 `String`，`split_whitespace` 交出的字段都借自它。下一轮读新的行时，旧的 `line` 就释放了。写入时用 `to_owned` 保存字符串，查询时却直接传 `key: &str`。为什么同一个缓存能接受两种写法？

<a id="capacity"></a>

### 入口里的三种失败为何共用一条提示？

命令行参数先经过一个元组模式。`(Some(raw), None)` 要求恰好有一个容量参数，数量不符时直接报告用法。数量正确以后才看 `raw: OsString` 的内容。

| 表达式 | 类型 | 不满足条件时 |
|---|---|---|
| `raw.to_str()` | `Option<&str>` | 参数不是合法 UTF-8 时得到 `None`，不再调用解析闭包 |
| 闭包里的 `s.parse::<NonZeroUsize>()` | `Result<NonZeroUsize, ParseIntError>` | `"0"`、`"two"` 或过大的数各有具体错误 |
| 对解析结果调用 `.ok()` | `Option<NonZeroUsize>` | 放弃具体错误，所有 `Err` 都变成 `None` |
| `.and_then(…)` 的结果再调用 `.ok_or_else(…)?` | 成功时取出 `NonZeroUsize` | 给任意来源的 `None` 加上“容量必须是正整数”，从 `main` 提前返回 |

`and_then` 直接采用闭包返回的 `Option`，不会多套一层。对照 [05 保留错误和跳过错误][p05-collect]，这里丢掉的是失败的具体原因，失败本身仍会阻止启动。

```rust
use std::num::NonZeroUsize;

let zero = "0".parse::<NonZeroUsize>();
let word = "two".parse::<NonZeroUsize>();
// 先借用错误比较分类，再消耗原来的 Result。
assert_ne!(zero.as_ref().unwrap_err().kind(), word.as_ref().unwrap_err().kind());
assert_eq!(zero.ok(), None);
assert_eq!(word.ok(), None);
assert_eq!("2".parse::<NonZeroUsize>().ok().map(NonZeroUsize::get), Some(2));
```

这里的 `Result::as_ref` 把 `&Result<T, E>` 转成 `Result<&T, &E>`，测试可先通过 `unwrap_err` 取错误引用，比较 `ParseIntError::kind` 返回的错误分类。随后 `ok` 按值消费原结果。成功那行的 `Option::map` 把非零整数交给 `get`，取出底层的 `usize`。命令行代码把非零类型保留到缓存内部，省去后续重复校验。

**接着读**　[10 · 成功但没有输出用 `Ok(None)` 表示][p10-execute] · [22 · 哪些转换需要先检查非零][p22-nonzero]

<a id="bounds"></a>

### 1　同一个类型，方法可以有不同要求

`values: HashMap<K, V>` 按键找到值，`order: VecDeque<K>` 单独维护访问顺序。两处都存键，读后面的约束时可以留意第二份键从哪里来。

先在 [库](https://github.com/jichen2002/rust-by-reading/blob/master/projects/09-lru-cache/src/lib.rs) 里看两份 `impl`。先沿用 [04 · 泛型窗口][p04-buffer] 的读法，`impl<K, V>` 声明两个类型名，`LruCache<K, V>` 把名字代入缓存。命令行的 `LruCache::<String, String>::new(…)` 同时把 K 和 V 选成 `String`。两个位置碰巧用了同一类型，库也允许它们不同。接下来对照 [04 · 读取器的 trait 约束][p04-generic]，看缓存里哪些操作真的要对键提出要求。

| 所在位置 | 编译器需要知道什么 | 哪一步需要这项能力 |
|---|---|---|
| `struct LruCache<K, V>` | 能存放键和值 | 定义字段时还没有比较、散列或复制 |
| `impl<K, V>` | 无额外限制 | 建立空表、遍历队列 |
| `impl<K: Hash + Eq, V>` | K 同时提供散列和相等判断 | 定位候选项并辨别键是否相同 |
| `put` 的 `where K: Clone` | 可以从一个键得到另一个拥有的键 | 新键要进入哈希表和队列两个容器 |
| `get<Q>` 的 `where` | 存入的键和查询参数能用同一种表示比较 | 通过切片查找，命中后再移动队列中的键 |

`get<Q>` 引入了第三个参数，每次调用都可以选不同的 Q。`V` 从头到尾没有额外限制。写入时按值移入，读取时借出，淘汰时按值移出。若在整个结构体上加 `V: Clone`，测试中只能移动的 `Handle` 就无法作为值，虽然没有任何操作需要复制它。

`NonZeroUsize` 表示容量已经大于零。后面若发现已满，就能断定队列中至少有一项。容量来自运行时命令行，所以作为普通字段保存。若要让容量也参与类型检查，可以用常量泛型。即使元素类型相同，长度不同的数组也属于不同的类型。

```rust
struct Slots<T, const N: usize>([Option<T>; N]);
fn capacity<T, const N: usize>(_: &Slots<T, N>) -> usize { N }
let small = Slots([Some("login"), None]);
let large = Slots([Some("login"), None, None]);
assert_eq!(capacity(&small), 2);
assert_eq!(capacity(&large), 3);
```

`const N: usize` 声明编译时的值参数，`Slots<T, N>` 把类型和值一起传进去。无法直接拿运行时解析的容量去填这个 N。

**接着读**　[12 · 谁选择请求类型，谁决定响应类型][p12-associated] · [14 · 原类型的泛型约束如何带到生成代码][p14-generics]

<a id="borrow"></a><a id="p09-borrow"></a>

### 2　把 K、V、Q 换成实际类型

读 `cache.get(key)` 时，已知 `K = String`、`V = String`。形参要求 `&Q`，实参是 `&str`，所以 `Q = str`。依次代入约束。

1. `K: Borrow<Q>` 变成 `String: Borrow<str>`。标准库为 `String` 提供了这种借法。调用 `borrow` 时只需给出指向同一段字节的切片。
2. `Q: Hash + Eq` 使哈希表能直接用查询词算出散列并检查相等。`Borrow` 还要求拥有形式和借用形式的相等、散列等行为一致。例如忽略大小写的键若直接借成按大小写比较的 `str`，就可能到错误的位置找键。
3. 普通泛型参数默认带有 `Sized`，要求其值的大小在编译时已知。仅凭 `str` 这个类型无法确定字节长度，`?Sized` 放宽默认要求。有固定大小的 `&str` 可以按值传参。`?Sized` 也仍允许 `u32` 这类定长类型。

若只需要把一个值看作另一种表示，`AsRef` 通常就够了。这里还要跨表示查哈希表，因此使用 `Borrow`。把查询写成同样使用标准库的独立例子，可以看到两次调用的 Q 不同。

```rust
use std::collections::HashMap;
let table = HashMap::from([(String::from("/login"), 7)]);
let owned = String::from("/login");
assert_eq!(table.get::<String>(&owned), Some(&7));
assert_eq!(table.get::<str>(owned.as_str()), Some(&7));
```

`put` 内部的 `self.get(&key)` 用的正是第一种形式。标准库为类型提供借为自身的实现。命令行里的查询使用第二种形式，无须为了查表再创建一个 `String`。

**对照阅读**　[08 · 从内存表取值时谁拥有字符串][p08-memory] · [15 · 类型大小已知，单个值也可能是零字节][p15-sized]

<a id="fields"></a>

### 3　get 借出值时，为什么还能改顺序？

| 命令结束后 | 队首到队尾 | 发生的事 |
|---|---|---|
| `PUT /login …` | /login | 新键放在队尾 |
| `PUT /cart …` | /login、/cart | 达到上限 |
| `GET /login` | /cart、/login | 找到下标 0，移出该键，再放到队尾 |
| `PUT /pay …` | /login、/pay | 从队首取走 /cart，再从表里移出对应值 |
| `GET /cart` | /login、/pay | 表里没有，`?` 提前交回 `None` |

`let value = self.values.get(key)?` 取得 `&V`。此时对 `self.values` 的共享借用还在。编译器可以区分两个字段，允许接下来独占地修改 `self.order`。如果此时调用一个要求 `&mut self` 的辅助方法，就会要求独占整个缓存，和仍要返回的 `value` 冲突。

`position` 通过 `&mut self` 推进迭代器。本例的闭包参数为 `&K`，通过 `k.borrow() == key` 比较借用形式。找到第一项后，迭代器已经取过这一项，仍可以继续向后走。

```rust
let mut keys = ["home", "login", "cart"].into_iter();
assert_eq!(keys.position(|k| k == "login"), Some(1));
assert_eq!(keys.next(), Some("cart"));
```

缓存里用的是临时迭代器。取到下标后不再使用它，对队列的共享借用也就结束了。接着可以可变借用队列，调用 `remove` 按值取出键，`push_back` 再取走它。命中过程中只移动键，不调用 `clone`。两个 `expect` 对应库维护的内部条件，普通的未命中在进入队列逻辑前就返回了。

从调用者看，`get(&mut self, key: &Q) -> Option<&V>` 的返回引用依照方法省略规则跟随接收者。可将借用关系读成 `get<'a, 'q>(&'a mut self, key: &'q Q) -> Option<&'a V>`，这里沿用原来的 Q 和约束。查询词可以先释放，但若后面还要用这个值，就不能在中途再次可变借用缓存。新一次写入可能正好淘汰它。

[集成测试](https://github.com/jichen2002/rust-by-reading/blob/master/projects/09-lru-cache/tests/cache.rs) 中还有一个容易看漏的引用层次。`c.put("a", 1)` 让 `K` 成为 `&str`，`keys()` 产出的 `&K` 就是 `&&str`。这里在迭代器上调用 `copied()`，每次复制出一个 `&str`，保留原字符串。稍后 `collect` 才消费这条惰性管线，得到可与 `["b", "a"]` 比较的向量。

**接着读**　[10 · 先释放借用守卫，再切换当前目录][p10-walk]

<a id="cost"></a>

### 4　这套表示的代价

哈希表按通常情形能很快确定命中。定位队列中的旧键却可能比较全部 n 个键，移除中间项也可能搬移其他元素。即便每次比较只花常数时间，命中和覆盖仍可能花 O(n) 时间。命令行还要计算字符串散列。追求常数时间的顺序更新时，可以让表存节点位置，用双向链接维护顺序，那又需要维护节点回收和链接一致性。

**回看**　[04 · 下次清空缓冲区前怎样保存一行][p04-buffer]

核对 [Borrow 的语义约定](https://doc.rust-lang.org/std/borrow/trait.Borrow.html)、[HashMap::get](https://doc.rust-lang.org/std/collections/struct.HashMap.html#method.get)、[Iterator::position](https://doc.rust-lang.org/std/iter/trait.Iterator.html#method.position)、[VecDeque::remove](https://doc.rust-lang.org/std/collections/struct.VecDeque.html#method.remove) 和 [常量泛型](https://doc.rust-lang.org/reference/items/generics.html#const-generics)。

[lookup]: ../../READING.md#lookup
[p04-buffer]: ../04-tail/GUIDE.md#buffer
[p04-generic]: ../04-tail/GUIDE.md#generic
[p05-collect]: ../05-slowlog/GUIDE.md#collect
[p08-memory]: ../08-kvserve/GUIDE.md#memory
[p10-execute]: ../10-treefs/GUIDE.md#execute
[p10-walk]: ../10-treefs/GUIDE.md#walk
[p12-associated]: ../12-middleware/GUIDE.md#associated
[p14-generics]: ../14-derive-builder/GUIDE.md#generics
[p15-sized]: ../15-mini-vec/GUIDE.md#sized
[p22-nonzero]: ../22-mini-service/GUIDE.md#nonzero
[r-errors]: ../../READING.md#r-errors
[r-types]: ../../READING.md#r-types
