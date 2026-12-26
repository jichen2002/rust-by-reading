//! 只允许存储线程修改内存表。重放与在线写入复用同一个 `Change::apply`。
//! 先跟踪一条 PUT，再看取消请求和写入失败分别发生在哪里。

use serde::{Deserialize, Serialize};
use std::{collections::HashMap, io};
use tokio::sync::{mpsc, oneshot};

/// 别名与原类型可以互换。键和值都归表所有，无需把 HTTP 请求的生命周期带进来。
pub(crate) type Entries = HashMap<String, String>;
pub(crate) const MAX_KEY: usize = 256;
pub(crate) const MAX_VALUE: usize = 64 * 1024;

/// HTTP 与重放共用同一条规则。按 UTF-8 字节限制键长，键必须能放在一个路径段里。
pub(crate) fn valid_key(key: &str) -> bool {
    !key.is_empty() && key.len() <= MAX_KEY && !key.contains('/') && !matches!(key, "." | "..")
}

/// 只有修改才会序列化。带字段的枚举让删除记录无需伪造一个空值。
/// serde 用 op 区分两种情况，未知字段会被拒绝，避免未来格式被旧代码误读。
#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "lowercase", deny_unknown_fields)]
pub(crate) enum Change {
    Put { key: String, value: String },
    Delete { key: String },
}

impl Change {
    /// 消耗修改。插入新键时表取得键和值，覆盖时保留已有的键，只换值。
    /// 删除不存在的键说明重放时缺少了前置记录。
    pub(crate) fn apply(self, entries: &mut Entries) -> io::Result<()> {
        match self {
            Self::Put { key, value } if valid_key(&key) && value.len() <= MAX_VALUE => {
                entries.insert(key, value);
            }
            Self::Delete { key } if valid_key(&key) => {
                if entries.remove(&key).is_none() {
                    return Err(io::Error::new(
                        io::ErrorKind::InvalidData,
                        "删除记录缺少对应键",
                    ));
                }
            }
            _ => {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "键或值超出存储约定",
                ));
            }
        }
        Ok(())
    }
}

/// 每条消息带一份一次性回信发送端。消息入队后，取消等待会丢弃回信接收端，不会从队列中撤回命令。
pub(crate) struct Message {
    pub command: Command,
    pub reply: oneshot::Sender<Reply>,
}

/// 查询不写日志，修改则携带一条可序列化的变更。
pub(crate) enum Command {
    Get(String),
    Write(Change),
}

/// 空字符串用 Value 表示。Missing 专指键不存在，Done 表示写入已确认。
#[derive(Debug, PartialEq)]
pub(crate) enum Reply {
    Value(String),
    Done,
    Missing,
}

/// 返回成功就意味着这条修改已同步。测试借助这个接口稳定复现写入故障。
pub(crate) trait CommitLog {
    fn commit(&mut self, change: &Change) -> io::Result<()>;
}

/// L 是日志实现的类型参数。线上持有 Journal，单元测试可以换成可控的故障实现。
pub(crate) struct Store<L> {
    pub entries: Entries,
    pub journal: L,
}

// 冒号右侧是 trait 约束，只有 L 提供 commit 方法时才会有下面的实现。
impl<L: CommitLog> Store<L> {
    /// 线程一直运行到所有发送者退出且队列为空，或遇到第一个存储错误。
    pub fn run(mut self, mut rx: mpsc::Receiver<Message>) -> io::Result<()> {
        // blocking_recv 在专用线程上等消息，返回 Option<Message>。while let 每轮重新匹配，
        // Some 时按值拆出两个字段，None 时直接结束循环，执行下方的 Ok(())。
        while let Some(Message { command, reply }) = rx.blocking_recv() {
            // ? 使本次及排队请求都无法拿到成功回执。持久化结果不确定时禁止继续写。
            let result = self.execute(command)?;
            // 客户端可能已断开。此时修改已经生效，回信失败不能回滚它。
            let _ = reply.send(result);
        }
        Ok(())
    }

    fn execute(&mut self, command: Command) -> io::Result<Reply> {
        match command {
            // 映射里的引用不能交给其他任务任意持有。复制出独立的字符串用于回复。
            Command::Get(key) => Ok(match self.entries.get(&key) {
                Some(value) => Reply::Value(value.clone()),
                None => Reply::Missing,
            }),
            // 匹配守卫仅借用 key 来判断。未命中的删除不写日志。
            Command::Write(Change::Delete { key }) if !self.entries.contains_key(&key) => {
                Ok(Reply::Missing)
            }
            Command::Write(change) => {
                // 先借给日志，再移动进内存表，最后才允许上层发送成功回执。
                self.journal.commit(&change)?;
                change.apply(&mut self.entries)?;
                Ok(Reply::Done)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 真正的磁盘故障难以稳定复现。用模拟日志控制提交结果，复用整个执行循环。
    // 两个无字段结构体只靠类型区分策略。形参 _: &Change 表示必须传入变更，但实现不读取它。
    struct Broken;
    impl CommitLog for Broken {
        fn commit(&mut self, _: &Change) -> io::Result<()> {
            Err(io::Error::other("模拟同步失败"))
        }
    }

    struct Success;
    impl CommitLog for Success {
        fn commit(&mut self, _: &Change) -> io::Result<()> {
            Ok(())
        }
    }

    fn write() -> Command {
        Command::Write(Change::Put {
            key: "k".into(),
            value: "new".into(),
        })
    }

    fn enqueue(tx: &mpsc::Sender<Message>, command: Command) -> oneshot::Receiver<Reply> {
        let (reply, response) = oneshot::channel();
        // try_send 不等待空位。这里预留了足够容量，即使存储循环尚未开始也应立即入队。
        tx.try_send(Message { command, reply }).unwrap();
        response
    }

    #[test]
    fn failed_commit_preserves_the_previous_value() {
        let mut store = Store {
            entries: Entries::from([("k".into(), "old".into())]),
            journal: Broken,
        };
        assert!(store.execute(write()).is_err());
        assert_eq!(store.entries["k"], "old");
    }

    #[test]
    fn failed_commit_stops_the_loop_without_acknowledging_queued_commands() {
        let store = Store {
            entries: Entries::new(),
            journal: Broken,
        };
        let (tx, rx) = mpsc::channel(2);
        let first = enqueue(&tx, write());
        let second = enqueue(&tx, Command::Get("k".into()));
        drop(tx);
        assert!(store.run(rx).is_err());
        // 没有回执的写入只能按“未知”处理，也不能再对外提供可能过期的读取。
        assert!(first.blocking_recv().is_err());
        assert!(second.blocking_recv().is_err());
    }

    #[test]
    fn queued_write_depends_on_previous_commit() {
        // 日志借用测试的向量。run 会消耗 Store，循环结束后仍能检查尝试过哪些键。
        struct Log<'a> {
            attempts: &'a mut Vec<String>,
            fail_a: bool,
        }

        // '_ 让实现适用于任意一次借用的生命周期，日志本身不能比 attempts 活得更久。
        impl CommitLog for Log<'_> {
            fn commit(&mut self, change: &Change) -> io::Result<()> {
                // 对 &Change 匹配，key 借到的是 &String。.. 忽略其余字段，克隆键后才可独立保存。
                let Change::Put { key, .. } = change else {
                    panic!("测试只提交 PUT");
                };
                self.attempts.push(key.clone());
                if self.fail_a && key == "A" {
                    return Err(io::Error::other("模拟 A 同步失败"));
                }
                Ok(())
            }
        }

        for fail_a in [false, true] {
            let mut attempts = Vec::new();
            let store = Store {
                entries: Entries::new(),
                journal: Log {
                    attempts: &mut attempts,
                    fail_a,
                },
            };
            let (tx, rx) = mpsc::channel(2);
            let put = |key: &str| {
                Command::Write(Change::Put {
                    key: key.to_owned(),
                    value: "new".into(),
                })
            };
            let first = enqueue(&tx, put("A"));
            // 先把 B 放进队列，再放弃接收它的结果。两次实验只改变 A 能否提交。
            drop(enqueue(&tx, put("B")));
            drop(tx);
            let result = store.run(rx);
            if fail_a {
                assert!(result.is_err());
                assert!(first.blocking_recv().is_err());
                assert_eq!(attempts, ["A"]);
            } else {
                result.unwrap();
                assert_eq!(first.blocking_recv().unwrap(), Reply::Done);
                assert_eq!(attempts, ["A", "B"]);
            }
        }
    }

    #[test]
    fn cancelled_waiter_does_not_cancel_queued_write() {
        let store = Store {
            entries: Entries::new(),
            journal: Success,
        };
        let (tx, rx) = mpsc::channel(2);
        drop(enqueue(&tx, write()));
        let response = enqueue(&tx, Command::Get("k".into()));
        drop(tx);
        // 没有活跃发送端时，blocking_recv 仍会把队列中已有的两条消息取完。
        store.run(rx).unwrap();
        assert_eq!(
            response.blocking_recv().unwrap(),
            Reply::Value("new".into())
        );
    }
}
