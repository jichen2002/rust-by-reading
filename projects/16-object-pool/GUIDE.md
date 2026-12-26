## 跟随两个字符串离开对象池，再回到池里

**相关路线**　[生命周期][r-lifetime] · [闭包捕获][r-closures] · [守卫与析构][r-guards] · [符号与库速查][lookup]

[query.rs](https://github.com/jichen2002/rust-by-reading/blob/master/projects/16-object-pool/src/query.rs) 中的 `append_pair` 处理 `tag=a&b` 时，先得到 `tag`，再得到 `a%26b`，最后写到输出。两个临时字符串在写入前都要保持有效。要是第二个拿不到，第一个怎么回去？

<a id="checkout"></a>

### 1　`checkout` 借了池，却取走了对象

打开 [lib.rs](https://github.com/jichen2002/rust-by-reading/blob/master/projects/16-object-pool/src/lib.rs)。`Pool<T>` 的 `free` 是 `RefCell<Vec<T>>`。向量像栈一样保存空闲对象。`RefCell` 让方法能通过 `&self` 短暂申请向量的独占访问，约束由运行时检查。对照 [10 的目录树][p10-borrow]，在那里守卫保护节点的内容，这里只需保护空闲列表。

```text
let value = self.free.borrow_mut().pop()?;
Some(Guard { pool: self, value: Some(value) })
```

| 表达式 | 得到的类型 | 使用之后 |
|---|---|---|
| `self.free.borrow_mut()` | `RefMut<'_, Vec<T>>` | 暂时独占空闲列表 |
| `.pop()` | `Option<T>` | 有对象就从列表按值取出 |
| `?` | `T` | 空池直接从 `checkout` 返回 `None` |
| `Some(Guard { … })` | `Option<Guard<'_, T>>` | 把取出的对象交给守卫 |

第一行的临时 `RefMut` 在分号处释放。守卫拥有一个独立的 `T`，没有继续独占列表。因此第一个守卫还活着，也可以申请第二个。若签名改成 `checkout(&mut self) -> Option<Guard<'_, T>>`，最初的借用将独占池并延续到守卫不再需要它时。第二次申请会被挡住。

这里有两层不同的 `Option`。对调用者，`None` 表示此刻没有对象可以借。守卫内部的 `Option<T>` 则预留一个状态，析构时可以取走 `T`，并在原位置留下 `None`。

<a id="lifetime"></a>

### 2　`'pool` 记录的是哪一段关系？

把方法签名中的省略写法读成 `fn checkout<'p>(&'p self) -> Option<Guard<'p, T>>`。守卫把 `&'p Pool<T>` 存在字段里，析构时还要用它归还对象。只要守卫将来还会使用这份引用，池就不能先被销毁。库文档中的 `compile_fail` 用例直接由编译器检查这个约束。

再看编码函数。这里有两份借用输入，不能靠省略规则猜返回的守卫跟谁关联。

```text
fn component<'p>(pool: &'p Pool<String>, input: &str)
    -> Result<Guard<'p, String>, &'static str>
```

`input` 的借用只在编码过程中使用。`Guard<'p, String>` 里的字符串拥有百分号编码后的字符，返回的守卫只依赖池。`&'static str` 则是固定错误消息的类型。三份生命周期各有不同的来由。

`component` 在 `checkout()` 后写 `.ok_or("没有空闲缓冲区")?`，先把 `Option` 转成 `Result`，再让 `?` 传播错误。前面的 `pop()?` 返回 `None`，这里则返回 `Err(...)`。同一个符号读取的是所在函数允许传播的那类结果。

**对照阅读**　[02 · 一行代码改变借用的最后使用点][p02-last-use] · [17 · 返回的锁守卫应该跟谁同寿命][p17-guard-lifetime]

<a id="deref"></a>

### 3　`Guard` 没有定义 `push`，为什么可以调用？

`Deref` 里的 `type Target = T` 指定解引用目标。`deref(&self) -> &T` 通过 `self.value.as_ref()` 取出 `Option<&T>`。守卫对外可用时一定装着对象，只有私有的析构逻辑会把这个字段变为 `None`，所以这里可以用 `expect` 表达这个内部不变量。可变版本通过 `as_mut` 得到 `Option<&mut T>`。

| 调用 | 实际需要的借用 |
|---|---|
| `buffer.push('%')` | 方法查找沿 `DerefMut` 找到 `String::push`，可变借用 `String` |
| `output.push_str(&key)` | 参数需要 `&str`，`&Guard<String>` 先转为 `&String`，再转为 `&str` |
| `*first += 1` | 测试中的 `Guard<i32>` 经可变解引用直接修改内部数字 |

`deref` 的输出引用跟随这一次对守卫的借用，不能借到池的整个生命周期。否则对象归还后，下一位使用者可能在旧引用还有效时修改它。

拿到 `&mut T` 也意味着可以换入另一个 `T`。例如 `std::mem::replace(&mut *guard, replacement)` 会交出原对象，同时把新值留在守卫里。析构时，池重置并收回的是这个新值。池限制了同时借出的槽位数，无法保证每个槽位始终保存最初的对象。[守卫的文档测试](https://github.com/jichen2002/rust-by-reading/blob/master/projects/16-object-pool/src/lib.rs) 演示了替换后的下一次借出。

下面用标准库里的 `Box<String>` 对照方法调用和参数转换，两者都通过借用访问字符串。

```rust
let mut text = Box::new(String::from("tag"));
text.push('=');
let mut out = String::new();
out.push_str(&text);
assert_eq!(out, "tag=");
```

**回看**　[15 · 有效长度决定能借出多长的切片][p15-slice]

<a id="drop"></a><a id="p16-drop"></a>

### 4　第二次申请失败时，第一个对象会去哪里？

正常流程在两个缓冲区都拿到后，才往输出追加 `tag=a%26b`。编码逐个读取 UTF-8 字节。`&` 对应字节 `0x26`，`byte >> 4` 得到高四位 `2`，`byte & 15` 得到低四位 `6`。用它们索引十六进制字符表，得到 `%26`。中文字符由多个字节组成，每个字节各自编码。

再看 `matches!(byte, b'-' | b'.' | b'_' | b'~')`。`b'-'` 是单个 `u8` 字面量，`|` 在模式里表示几个备选项，`matches!` 把匹配结果变成布尔值。这里与前面的 ASCII 字母数字检查用 `||` 短路连接。测试中的 `a=b+c` 作为值会变成 `a%3Db%2Bc`，因为 `split_once('=')` 只把整行的第一个等号用作分隔符，值里的等号和加号都要编码。

| 时刻 | 两个对象的池 | 只有一个对象的池 |
|---|---|---|
| 借出键的缓冲区后 | 剩 1 个 | 剩 0 个 |
| 再申请值的缓冲区 | 成功，剩 0 个 | 失败，`?` 准备返回 |
| 离开 `append_pair` | 先释放 value 再释放 key，恢复到 2 个 | 释放 key，恢复到 1 个 |

这就是资源获取即初始化（RAII）的实际用处。`Guard` 的存活代表一个对象正被占用，离开作用域自动运行 `Drop::drop`。提前返回也要析构已经初始化的局部变量。与 Go 常见的 `defer` 对照，Rust 的清理由类型提供，通常随局部作用域结束，也可以显式调用 `drop(guard)` 提前归还。

`drop(&mut self)` 只有守卫的可变借用，不能直接把字段移走而留下未初始化的位置。`Option::take` 用 `None` 替换原值，把之前的 `Some(value)` 交给局部变量。

```rust
let mut slot = Some(String::from("tag"));
let mut owned = slot.take().unwrap();
assert!(slot.is_none());
let capacity = owned.capacity();
owned.clear();
assert!(owned.is_empty());
assert_eq!(owned.capacity(), capacity);
```

`(self.pool.reset)(&mut value)` 调用类型为 `fn(&mut T)` 的函数指针字段。小写 `fn` 表示函数指针，不能存放带捕获环境的闭包。这里传入 `String::clear`，它清空逻辑长度并保留分配的容量。最后 `push` 把对象送回空闲列表。

**回看**　[15 · 离开作用域时只析构有效元素][p15-drop]

**接着读**　[22 · 排队算不算超时，许可何时归还][p22-order] · [23 · 恢复原路径时为什么也要用 `take`][p23-tls]

<a id="fn-pointer"></a>

#### 为什么测试还可以把闭包传给函数指针？

`Pool::new` 的第二个参数要求 `fn(&mut T)`。在 `T = String` 时，`String::clear` 是函数项，传入时转换成签名匹配的函数指针。库测试选择 `T = i32`，传入 `|value| *value = 0`。这里的 `value` 是调用时才传入的参数，闭包没有捕获任何外部变量，所以它同样可以[转换为函数指针](https://doc.rust-lang.org/reference/types/function-pointer.html)。

```rust
let reset: fn(&mut i32) = |value| *value = 0;
let mut count = 7;
reset(&mut count);
assert_eq!(count, 0);
```

只把字面量换成读取局部变量 `initial`。即使这次它的值也是 0，闭包仍要保存对外部变量的访问方式，普通函数指针无法携带这份环境。

```compile_fail,E0308
let initial = 0;
let reset: fn(&mut i32) = |value| *value = initial; // E0308，捕获了 initial
let mut count = 7;
reset(&mut count);
assert_eq!(count, 0);
```

对照 [06 的闭包捕获][p06-capture]。`Fn`、`FnMut`、`FnOnce` 描述闭包如何被调用，小写 `fn` 指明这里实际保存的类型。如果希望每个池都能保存自己的初始值，一种做法是让池再接收类型参数 `F: Fn(&mut T)`，在字段里保存整个 `F`。本例只用固定的清理函数。

这个约定要求重置函数不会 panic。`clear` 不保证擦除内存中的旧字节，池也可能一直保留处理大输入时增长的容量。`mem::forget` 和进程直接中止都能跳过析构，不能把一定运行析构当成内存安全的前提。

### 核对依据

[Drop](https://doc.rust-lang.org/std/ops/trait.Drop.html) · [析构作用域](https://doc.rust-lang.org/reference/destructors.html#drop-scopes) · [Deref](https://doc.rust-lang.org/std/ops/trait.Deref.html) · [DerefMut](https://doc.rust-lang.org/std/ops/trait.DerefMut.html) · [Option::take](https://doc.rust-lang.org/std/option/enum.Option.html#method.take) · [String::clear](https://doc.rust-lang.org/std/string/struct.String.html#method.clear)

[lookup]: ../../READING.md#lookup
[p02-last-use]: ../02-minigrep/GUIDE.md#last-use
[p06-capture]: ../06-pargrep/GUIDE.md#capture
[p10-borrow]: ../10-treefs/GUIDE.md#borrow
[p15-drop]: ../15-mini-vec/GUIDE.md#drop
[p15-slice]: ../15-mini-vec/GUIDE.md#slice
[p17-guard-lifetime]: ../17-bounded-queue/GUIDE.md#guard-lifetime
[p22-order]: ../22-mini-service/GUIDE.md#order
[p23-tls]: ../23-mini-tracing/GUIDE.md#tls
[r-closures]: ../../READING.md#r-closures
[r-guards]: ../../READING.md#r-guards
[r-lifetime]: ../../READING.md#r-lifetime
