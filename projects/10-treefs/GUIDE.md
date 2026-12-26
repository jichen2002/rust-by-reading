## 从 `cd notes` 看目录为什么还在

[tree.rs](https://github.com/jichen2002/rust-by-reading/blob/master/projects/10-treefs/src/tree.rs) 中的 `Tree` 有两个字段。`root` 记住整棵树的起点，`cwd` 表示当前工作目录。创建时它们指向同一个对象，进入 `notes` 后分别指向根和孩子。这时执行 `mkdir archive`，需要通过共享的节点修改目录内容。

<a id="owners"></a>

### 1　父子关系为什么有两个类型？

先读 `Contents::Directory(BTreeMap<String, Rc<Node>>)`。按名字查找得到一个子节点的强引用句柄。用有序映射使 `ls` 可以按键的顺序遍历，无需再对名称排序。文件变体只存 `String`，不能在其中插入孩子。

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

<a id="borrow"></a>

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

<a id="walk"></a>

### 3　从查找到切换，什么时候可以释放借用？

`Node::child` 中的 `children.get(name)` 得到 `Option<&Rc<Node>>`，里面的引用依赖目录的共享借用。`.cloned()` 把它转换成 `Option<Rc<Node>>`，即使返回时共享守卫释放，新的强引用仍然有效。`ok_or_else` 仅在没有孩子时调用闭包构造错误消息。

`cd` 先得到候选节点，通过短暂共享借用确认它是目录，再把句柄移给 `self.cwd`。这里需要 `&mut self`，因为实际改写了树的字段。向上走时，`unwrap_or_else` 只在 `upgrade` 失败时克隆根。合法会话中树始终持有根且没有删除命令，只有根没有父节点。

`pwd` 每次向上升级一次弱引用，按叶到根的顺序复制名字，最后反转并连接。`ls` 的 `keys().map(String::as_str)` 惰性地产生借来的名称，`collect` 收集为 `Vec<&str>`。`join` 在共享守卫释放前组装出独立的 `String`。这两种输出都可以离开目录继续存在。

这棵树只供单线程使用。引用计数没有跨线程同步，`RefCell` 也没有让另一条线程等候的锁。所有文件内容和命令输出留在内存，适合短会话。

### 核对依据

[Rc::clone 与 downgrade](https://doc.rust-lang.org/std/rc/struct.Rc.html#method.downgrade) · [Weak::upgrade](https://doc.rust-lang.org/std/rc/struct.Weak.html#method.upgrade) · [RefCell 的借用规则](https://doc.rust-lang.org/std/cell/struct.RefCell.html#method.borrow_mut) · [BTreeMap 的遍历顺序](https://doc.rust-lang.org/std/collections/struct.BTreeMap.html)
