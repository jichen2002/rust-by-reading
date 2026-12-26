## 从 `cd notes` 看目录为什么还在

**相关路线**　[错误与短路][r-errors] · [守卫与析构][r-guards] · [符号与库速查][lookup]

[tree.rs](https://github.com/jichen2002/rust-by-reading/blob/master/projects/10-treefs/src/tree.rs) 中的 `Tree` 有两个字段。`root` 记住整棵树的起点，`cwd` 表示当前工作目录。创建时它们指向同一个对象，进入 `notes` 后分别指向根和孩子。这时执行 `mkdir archive`，需要通过共享的节点修改目录内容。

<a id="owners"></a>

### 1　父子关系为什么有两个类型？

先读 `Contents::Directory(BTreeMap<String, Rc<Node>>)`。映射持有子节点的强引用句柄，查找命中时先借出这份句柄，再由 `Node::child` 克隆一份。用有序映射使 `ls` 可以按键的顺序遍历，无需再对名称排序。文件变体只存 `String`，不能在其中插入孩子。

`Rc<T>` 通过非原子引用计数让多个持有者共享堆上的同一个 `T`。`Rc::clone(&root)` 新建一个句柄，底层节点无需实现 `Clone`。与普通的 `&Node` 相比，这个句柄本身就可以让节点保持存活。把每条命令执行完、临时变量释放后的强引用数列出来。

| 命令后 | 根节点 | notes 节点 |
|---|---|---|
| 初始 | 2，分别来自 root、cwd | 尚未创建 |
| `mkdir notes` | 2，孩子的父指针不计入 | 1，来自根目录映射 |
| `cd notes` | 1，来自 root | 2，来自根目录和 cwd |
| `cd ..` | 2 | 1 |

孩子用 `Rc::downgrade(&self.cwd)` 创建 `Weak<Node>`。它保留找到分配的能力，却不阻止其中的值被销毁。若孩子也强持有父节点，根和孩子会互相维持非零强计数，外部句柄都释放后仍有一圈强引用。

```rust
use std::rc::Rc;

let owner = Rc::new(String::from("notes"));
let link = Rc::downgrade(&owner);
let copy = link.upgrade().unwrap();
assert!(Rc::ptr_eq(&owner, &copy));
drop(owner);
assert!(link.upgrade().is_some());
drop(copy);
assert!(link.upgrade().is_none());
```

`upgrade()` 产生 `Option<Rc<T>>`。成功时拿到一份新的强引用，示例中的 `copy` 就能独自保住字符串。最后一个强引用消失后，弱引用仍可能让控制信息留在分配里，但已不能取回字符串。根节点直接使用 `Weak::new()` 表示没有父目录。

**回看**　[06 · 共享查询词，匹配行随报告返回][p06-tasks]

<a id="borrow"></a><a id="p10-borrow"></a>

### 2　`&self` 怎么还能插入新文件？

`Tree::create` 没有替换 `root` 或 `cwd`。它沿着 `cwd` 的共享引用访问 `RefCell<Contents>`，在运行时申请修改内部值的独占权。这个模式叫内部可变性。`Rc` 解决谁让对象存活，`RefCell` 负责同一时刻允许哪一种访问。

| 操作 | 返回值 | 此时允许的下一次借用 |
|---|---|---|
| `contents.borrow()` | `Ref<'_, Contents>` 共享守卫 | 可以继续共享借用 |
| `contents.borrow_mut()` | `RefMut<'_, Contents>` 独占守卫 | 守卫释放前无法再次借用 |

`&mut *current` 中，`*` 通过守卫取得内部位置，`&mut` 再借这个位置。`let Contents::Directory(children) = … else …` 匹配枚举，`children` 推断为映射的可变引用。插入时映射接收新节点的所有权，方法返回时守卫析构，下一条命令又可以读取目录。

```rust
use std::cell::RefCell;
use std::rc::Rc;

let a = Rc::new(RefCell::new(0));
let b = Rc::clone(&a);
let guard = a.borrow();
assert_eq!(*guard, 0);
assert!(b.try_borrow_mut().is_err());
drop(guard);
*b.borrow_mut() += 1;
assert_eq!(*a.borrow(), 1);
```

同一节点的不同句柄仍然检查同一份借用状态。`try_borrow_mut` 用 `Result` 报告冲突，直接调用 `borrow_mut` 则会 panic。这个例子中特意用 `drop` 结束守卫。即使刚刚完成了最后一次读取，具名守卫在被销毁前仍然控制着运行时借用。

**接着读**　[11 · 用 `Cell` 记录实际取过几项][p11-inspect] · [16 · 守卫持有对象，也保留对池的借用][p16-checkout] · [19 · 单线程执行器能借哪些局部数据][p19-local] · [23 · 线程局部的 `RefCell` 也要检查借用][p23-tls]

<a id="walk"></a>

### 3　从查找到切换，什么时候可以释放借用？

`Node::child` 中的 `children.get(name)` 得到 `Option<&Rc<Node>>`，里面的引用依赖目录的共享借用。`.cloned()` 把它转换成 `Option<Rc<Node>>`，即使返回时共享守卫释放，新的强引用仍然有效。`ok_or_else` 仅在没有孩子时调用闭包构造错误消息。

`cd` 先得到候选节点，通过短暂共享借用确认它是目录，再把句柄移给 `self.cwd`。这里需要 `&mut self`，因为实际改写了树的字段。向上走时，`unwrap_or_else` 只在 `upgrade` 失败时克隆根。合法会话中树始终持有根且没有删除命令，只有根没有父节点。

`pwd` 每次向上升级一次弱引用，按叶到根的顺序复制名字，最后反转并连接。`ls` 的 `keys().map(String::as_str)` 惰性地产生借来的名称，`collect` 收集为 `Vec<&str>`。`join` 在共享守卫释放前组装出独立的 `String`。这两种输出都可以离开目录继续存在。

这棵树只供单线程使用。引用计数没有跨线程同步，`RefCell` 也没有让另一条线程等候的锁。所有文件内容和命令输出留在内存，适合短会话。

**回看**　[09 · 借出值的同时修改另一个字段][p09-fields]

<a id="execute"></a>

### 4　为什么一次命令要返回两层结果？

`Tree::execute` 要分别回答“命令执行成功了吗”和“有没有一行要输出”。`Result<Option<String>, String>` 最外层决定是否继续处理脚本，内层只在成功时出现。下面三行从空树开始依次执行。

| 命令 | `execute` 的返回值 | `replay` 的下一步 |
|---|---|---|
| `mkdir notes` | `Ok(None)` | 目录已创建，报告不变 |
| `ls` | `Ok(Some(String::from("notes")))` | 在内存报告中追加 `"notes\n"` |
| `write todo` | `Err(String::from("write 需要名称和内容"))` | 加上第 3 行的位置，提前返回，先前的报告也不会写到标准输出 |

`replay` 先用 `map_err` 给失败补行号，`?` 成功时取出的类型是 `Option<String>`。接着 `if let Some(text)` 只处理需要输出的命令。空目录执行 `ls` 时得到 `Some(String::new())`，依然要输出一个换行。[`siblings_and_nested_paths_are_independent` 测试](https://github.com/jichen2002/rust-by-reading/blob/master/projects/10-treefs/src/tree.rs) 对比了这两种情形。

**回看**　[05 · 两步都可能得到 `None`][p05-and-then] · [09 · 用 `ok` 把不同失败合成缺失][p09-capacity]

<a id="split"></a>

#### 写入空文本和漏写分隔空格有什么区别？

比较 `"write todo"` 和 `"write todo "`，第二个命令末尾多一个空格。`line.split_once(' ')` 已经把动词和剩余参数分开，`write` 分支再对参数做一次相同的切分。下面只保留切分步骤，名字和正文都借自 `arg`。

```rust
fn parts(arg: &str) -> Result<(&str, &str), String> {
    let (name, text) = arg.split_once(' ').ok_or("write 需要名称和内容")?;
    Ok((name, text))
}

assert_eq!(parts("todo"), Err(String::from("write 需要名称和内容")));
assert_eq!(parts("todo "), Ok(("todo", "")));
assert_eq!(parts("todo  阅读 Rust"), Ok(("todo", " 阅读 Rust")));
```

`split_once` 产出 `Option<(&str, &str)>`。`ok_or` 接收错误字面量，得到 `Result<(&str, &str), &'static str>`。失败时，`?` 在这里通过 `From<&str> for String` 把错误转换成函数约定的 `String`，对照 [05 把 `?` 展开成 `match` 后的错误转换][p05-output]。成功时只拆出两个切片，`Tree::execute` 到 `text.to_owned()` 才为文件内容创建独立的字符串。

### 核对依据

[Rc::clone 与 downgrade](https://doc.rust-lang.org/std/rc/struct.Rc.html#method.downgrade) · [Weak::upgrade](https://doc.rust-lang.org/std/rc/struct.Weak.html#method.upgrade) · [RefCell 的借用规则](https://doc.rust-lang.org/std/cell/struct.RefCell.html#method.borrow_mut) · [BTreeMap 的遍历顺序](https://doc.rust-lang.org/std/collections/struct.BTreeMap.html)

[lookup]: ../../READING.md#lookup
[p05-and-then]: ../05-slowlog/GUIDE.md#and-then
[p05-output]: ../05-slowlog/GUIDE.md#output
[p06-tasks]: ../06-pargrep/GUIDE.md#tasks
[p09-capacity]: ../09-lru-cache/GUIDE.md#capacity
[p09-fields]: ../09-lru-cache/GUIDE.md#fields
[p11-inspect]: ../11-iterkit/GUIDE.md#inspect
[p16-checkout]: ../16-object-pool/GUIDE.md#checkout
[p19-local]: ../19-mini-executor/GUIDE.md#local
[p23-tls]: ../23-mini-tracing/GUIDE.md#tls
[r-errors]: ../../READING.md#r-errors
[r-guards]: ../../READING.md#r-guards
