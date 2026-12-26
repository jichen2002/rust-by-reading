//! 一条线程同时驱动多个 TCP 回显任务。先读 serve 主循环，再看 echo.rs 的读写。
//! Token 关联 OS 事件与连接，Waker 把等待这条连接的任务放回就绪队列。

mod echo;

use echo::Echo;
// as 只给导入的类型起别名。Reactor 收集系统事件，标准库的 Poll 表示一次任务轮询的结果。
use mio::{Events, Interest, Poll as Reactor, Token, net::TcpListener};
use std::{
    collections::HashMap,
    future::Future,
    io::{self, ErrorKind},
    pin::Pin,
    sync::{Arc, Mutex},
    task::{Context, Poll, Wake, Waker},
    time::{Duration, Instant},
};

const LISTENER: Token = Token(0);
type Queue = Arc<Mutex<Vec<Token>>>;

/// 只传递编号。所有通知都由事件循环所在的线程发出，锁不会跨过 poll。
struct Ticket {
    id: Token,
    ready: Queue,
}

impl Wake for Ticket {
    fn wake(self: Arc<Self>) {
        self.ready.lock().unwrap().push(self.id);
    }
}

/// 接受 1 到 256 条连接，全部读到 EOF 后返回累计写回的字节数。
/// limit 限制整批时间。任何连接发生 IO 错误或整批超时，立即返回并关闭全部连接。
pub fn serve(mut listener: TcpListener, count: usize, limit: Duration) -> io::Result<u64> {
    if !(1..=256).contains(&count) {
        return Err(io::Error::new(
            ErrorKind::InvalidInput,
            "连接数应为 1..=256",
        ));
    }
    let start = Instant::now();
    let mut reactor = Reactor::new()?;
    reactor
        .registry()
        .register(&mut listener, LISTENER, Interest::READABLE)?;
    // Events 是可复用的事件缓冲区，容量限制一次取回的事件数，与总连接数分开。
    let mut events = Events::with_capacity(128);
    let mut tasks: HashMap<Token, Echo> = HashMap::new();
    let ready = Queue::default();
    let mut accepted = 0;
    let mut total = 0;

    while accepted < count || !tasks.is_empty() {
        // Instant 用来量经过的时间。saturating_sub 在耗时超过期限时返回零，避免出现负时长。
        let left = limit.saturating_sub(start.elapsed());
        if left.is_zero() {
            return Err(io::Error::new(ErrorKind::TimedOut, "回显超时"));
        }
        // 有任务主动让出时，取一次现有事件就继续。没有就绪任务时阻塞等待。
        let wait = if ready.lock().unwrap().is_empty() {
            left
        } else {
            Duration::ZERO
        };
        match reactor.poll(&mut events, Some(wait)) {
            Err(e) if e.kind() == ErrorKind::Interrupted => continue,
            result => result?,
        }
        for event in &events {
            let id = event.token();
            if id == LISTENER {
                // 一次可读事件可能对应多条连接，持续接受直到暂时取不到或达到目标。
                while accepted < count {
                    let (mut stream, _) = match listener.accept() {
                        Ok(pair) => pair,
                        Err(e) if e.kind() == ErrorKind::WouldBlock => break,
                        Err(e) if e.kind() == ErrorKind::Interrupted => continue,
                        Err(e) => return Err(e),
                    };
                    accepted += 1;
                    let id = Token(accepted); // 编号不复用，旧事件不会命中新连接。
                    reactor
                        .registry()
                        .register(&mut stream, id, Interest::READABLE)?;
                    tasks.insert(id, Echo::new(stream));
                    ready.lock().unwrap().push(id);
                    if accepted == count {
                        reactor.registry().deregister(&mut listener)?;
                    }
                }
            } else if let Some(task) = tasks.get_mut(&id) {
                // 事件只说明值得重试。取走等待者，多条事件也只唤醒一次。
                if let Some(waker) = task.waiter.take() {
                    waker.wake();
                }
            }
        }

        // take 拿走当前批次，原处留下空 Vec。轮询期间的自唤醒排到下一批。
        let batch = std::mem::take(&mut *ready.lock().unwrap());
        for id in batch {
            let task = tasks.get_mut(&id).expect("只有活跃连接会进入就绪队列");
            let waker = Waker::from(Arc::new(Ticket {
                id,
                ready: Arc::clone(&ready),
            }));
            let mut cx = Context::from_waker(&waker);
            // get_mut 借出的 task 已经是 &mut Echo。&mut *task 从同一位置再借一次，
            // 把短借用按值交给 Pin::new，poll 返回后仍能用 task 访问连接。
            match Pin::new(&mut *task).poll(&mut cx) {
                Poll::Ready(result) => {
                    total += result?;
                    reactor.registry().deregister(&mut task.stream)?;
                    tasks.remove(&id); // 丢弃 TcpStream，正常客户端可以读到 EOF。
                }
                Poll::Pending => {
                    let interest = task.interest();
                    if task.registered != interest {
                        reactor
                            .registry()
                            .reregister(&mut task.stream, id, interest)?;
                        task.registered = interest;
                    }
                }
            }
        }
    }
    Ok(total)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn invalid_counts_and_deadline_fail_before_waiting() {
        // 三组都给零时长。前两组先被参数检查拒绝，只有合法的连接数才走到超时检查。
        for (count, kind) in [
            (0, ErrorKind::InvalidInput),
            (257, ErrorKind::InvalidInput),
            (1, ErrorKind::TimedOut),
        ] {
            let listener = TcpListener::bind("127.0.0.1:0".parse().unwrap()).unwrap();
            assert_eq!(
                serve(listener, count, Duration::ZERO).unwrap_err().kind(),
                kind
            );
        }
    }
}
