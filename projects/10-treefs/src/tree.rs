//! 目录拥有孩子，孩子只弱引用父目录。先读 Tree::new，再跟一次 mkdir 和 cd ..。
//! 所有节点留在同一线程，所需类型都来自标准库。

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::{Rc, Weak};

// BTreeMap 按键的 Ord 顺序遍历。目录持有每个孩子的 Rc 强引用，文件则只保存文本。
enum Contents {
    File(String),
    Directory(BTreeMap<String, Rc<Node>>),
}

struct Node {
    name: String,
    parent: Weak<Node>,
    // 节点的名字和父边固定，只有内容需要透过共享引用修改。
    contents: RefCell<Contents>,
}

impl Node {
    /// 返回独立的强引用。离开函数时归还目录的共享借用，调用者仍能使用子节点。
    fn child(&self, name: &str) -> Result<Rc<Node>, String> {
        // borrow 得到 Ref<Contents>。&* 先解引用守卫再借内容，模式不会移走映射。
        let contents = self.contents.borrow();
        let Contents::Directory(children) = &*contents else {
            return Err("当前节点不是目录".into());
        };
        // get 返回 Option<&Rc<Node>>，cloned 只增加强引用计数。
        children
            .get(name)
            .cloned()
            .ok_or_else(|| format!("找不到 {name}"))
    }
}

/// root 保持整棵树存活。cwd 是当前目录的另一份强引用，切换它不会搬动任何节点。
struct Tree {
    root: Rc<Node>,
    cwd: Rc<Node>,
}

impl Tree {
    fn new() -> Self {
        // Rc::new 分配一个节点。根没有父目录，Weak::new() 构造的空弱引用无法升级。
        let root = Rc::new(Node {
            name: String::new(),
            parent: Weak::new(),
            contents: RefCell::new(Contents::Directory(BTreeMap::new())),
        });
        Self {
            // 先为 cwd 增加一个强引用，再把原句柄移入 root 字段。两个字段起初指向同一节点。
            cwd: Rc::clone(&root),
            root,
        }
    }

    /// 只允许创建新节点。拒绝同名项，让输入脚本不会意外覆盖目录或旧文件。
    fn create(&self, name: &str, contents: Contents) -> Result<(), String> {
        // matches! 里的 | 表示任选一种模式。contains 既可接收单个字符，也可接收逐字符判断的函数。
        if matches!(name, "" | "." | "..")
            || name.contains('/')
            || name.contains(char::is_whitespace)
        {
            return Err(format!("无效名称 {name}"));
        }
        // borrow_mut 在运行时取得独占借用。返回时守卫释放，下一条命令可以重新借。
        let mut current = self.cwd.contents.borrow_mut();
        // 先通过 RefMut 解引用，再借出 &mut Contents。匹配后 children 是 &mut BTreeMap<String, Rc<Node>>。
        let Contents::Directory(children) = &mut *current else {
            return Err("当前节点不是目录".into());
        };
        if children.contains_key(name) {
            return Err(format!("{name} 已存在"));
        }
        let child = Rc::new(Node {
            name: name.to_owned(),
            // downgrade 生成弱引用，不增加父节点的强计数，不会靠这条回边留住整棵树。
            parent: Rc::downgrade(&self.cwd),
            contents: RefCell::new(contents),
        });
        children.insert(name.to_owned(), child);
        Ok(())
    }

    /// 只支持一步切换，根目录执行 cd .. 留在原地。先验证目标再替换 cwd。
    fn cd(&mut self, name: &str) -> Result<(), String> {
        let next = match name {
            "/" => Rc::clone(&self.root),
            // upgrade 尝试取回 Option<Rc<Node>>。只有得到 None，才调用闭包再取一份根句柄。
            ".." => self
                .cwd
                .parent
                .upgrade()
                .unwrap_or_else(|| Rc::clone(&self.root)),
            _ => self.cwd.child(name)?,
        };
        // 这个临时 Ref 在 if 结束前已释放，所以后面可以移走 next。
        if matches!(&*next.contents.borrow(), Contents::File(_)) {
            return Err(format!("{name} 不是目录"));
        }
        self.cwd = next;
        Ok(())
    }

    /// 沿弱引用逆向走到根。只克隆路径上的名字，反转后用斜杠连接。
    fn pwd(&self) -> String {
        let mut names = Vec::new();
        let mut node = Rc::clone(&self.cwd);
        // 每一步只在成功取得父节点时执行。根的 upgrade() 返回 None，因此根的空名字不会入列。
        while let Some(parent) = node.parent.upgrade() {
            names.push(node.name.clone());
            node = parent;
        }
        names.reverse();
        format!("/{}", names.join("/"))
    }

    /// Ok(None) 表示命令成功但不输出，Ok(Some(text)) 交出一行，Err 终止会话。
    /// write 的第二个空格之后全部作为内容。
    fn execute(&mut self, line: &str) -> Result<Option<String>, String> {
        // split_once 在第一个空格处拆成两个 &str。没有空格时，unwrap_or 直接采用备用元组。
        let (verb, arg) = line.split_once(' ').unwrap_or((line, ""));
        match verb {
            "mkdir" => self.create(arg, Contents::Directory(BTreeMap::new()))?,
            "write" => {
                // ok_or 把缺少分隔空格的 None 变成 Err(&str)。? 在失败分支通过 From<&str> 生成 String。
                // 空格存在时即使正文为空也会得到 Some((name, ""))，此时继续创建文件。
                let (name, text) = arg.split_once(' ').ok_or("write 需要名称和内容")?;
                self.create(name, Contents::File(text.to_owned()))?;
            }
            "cd" => self.cd(arg)?,
            "pwd" if line == "pwd" => return Ok(Some(self.pwd())),
            "cat" => {
                let node = self.cwd.child(arg)?;
                let contents = node.contents.borrow();
                let Contents::File(text) = &*contents else {
                    return Err(format!("{arg} 不是文件"));
                };
                // text 是 &String。复制文件内容，等局部守卫释放后，调用者仍能拿到这一行。
                return Ok(Some(text.clone()));
            }
            "ls" if line == "ls" => {
                let contents = self.cwd.contents.borrow();
                let Contents::Directory(children) = &*contents else {
                    return Err("当前节点不是目录".into());
                };
                // keys 按键序借出 &String，map 转成 &str，collect 收齐为 Vec<&str>。
                // 最后的 join 在守卫仍有效时把借来的名字拼成独立的 String。
                let names: Vec<_> = children.keys().map(String::as_str).collect();
                return Ok(Some(names.join(" ")));
            }
            _ => return Err(format!("无法识别 {line}")),
        }
        Ok(None)
    }
}

/// 每次从空树开始。保留非空行的原文以及原始行号，出错即丢弃本次报告。
pub fn replay(input: &str) -> Result<String, String> {
    let mut tree = Tree::new();
    let mut output = String::new();
    for (index, line) in input.lines().enumerate() {
        if line.is_empty() {
            continue;
        }
        // map_err 只给失败补行号。? 解开外层 Result，if let 再对内层 Option 匹配。
        // 即使 text 是空字符串，Some 也要输出换行，只有 None 不追加任何内容。
        if let Some(text) = tree
            .execute(line)
            .map_err(|e| format!("第 {} 行，{e}", index + 1))?
        {
            output.push_str(&text);
            output.push('\n');
        }
    }
    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeping_a_child_does_not_keep_its_parent_alive() {
        let mut tree = Tree::new();
        tree.execute("mkdir notes").unwrap();
        tree.cd("notes").unwrap();
        let child = Rc::clone(&tree.cwd);
        // ptr_eq 比较两份强引用是否指向同一分配，节点本身无须实现 PartialEq。
        assert!(Rc::ptr_eq(&child.parent.upgrade().unwrap(), &tree.root));
        // child 仍有自己的强引用，父节点失去最后一份强引用后，孩子的弱引用就无法升级。
        drop(tree);
        assert!(child.parent.upgrade().is_none());
        assert_eq!(child.name, "notes");
    }

    #[test]
    fn runtime_borrow_ends_when_the_guard_drops() {
        let tree = Tree::new();
        // cwd 和 root 指向同一节点。try_borrow_mut 用 Err 报告冲突，便于检查释放前后两种结果。
        let shared = tree.cwd.contents.borrow();
        assert!(tree.root.contents.try_borrow_mut().is_err());
        drop(shared);
        assert!(tree.root.contents.try_borrow_mut().is_ok());
    }

    #[test]
    fn siblings_and_nested_paths_are_independent() {
        let script = "cd ..\npwd\nmkdir b\ncd b\nmkdir a\ncd a\npwd\ncd /\npwd\n";
        assert_eq!(replay(script).unwrap(), "/\n/b/a\n/\n");
        assert_eq!(replay("ls\nwrite a   text \ncat a").unwrap(), "\n  text \n");
    }

    #[test]
    fn rejects_collisions_and_invalid_targets() {
        for script in [
            "mkdir .",
            "mkdir a/b",
            "mkdir x\nwrite x value",
            "cd none",
            "mkdir x\ncat x",
            "write x a\ncd x",
        ] {
            assert!(replay(script).is_err(), "{script}");
        }
    }
}
