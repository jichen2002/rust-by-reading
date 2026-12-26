//! 单条连接的 Future。持有未写完的字节和下次需要唤醒的任务。
//! socket 已设成非阻塞，读写暂时无法推进时把控制权还给外层。

use mio::{Interest, net::TcpStream};
use std::{
    future::Future,
    io::{self, ErrorKind, Read, Write},
    pin::Pin,
    task::{Context, Poll, Waker},
};

/// buffer[start..end] 恰好是已经读到、还没有写回的那部分。
pub(crate) struct Echo {
    pub stream: TcpStream,
    pub waiter: Option<Waker>,
    pub registered: Interest,
    // [u8; 4096] 是定长数组类型，下方 [0; 4096] 则是用 4096 个零构造该数组。
    buffer: [u8; 4096],
    start: usize,
    end: usize,
    written: u64,
}

impl Echo {
    pub fn new(stream: TcpStream) -> Self {
        Self {
            stream,
            waiter: None,
            registered: Interest::READABLE,
            buffer: [0; 4096],
            start: 0,
            end: 0,
            written: 0,
        }
    }

    /// 还有积压字节时暂停读入，直到写端重新有容量。
    pub fn interest(&self) -> Interest {
        if self.start < self.end {
            Interest::WRITABLE
        } else {
            Interest::READABLE
        }
    }
}

impl Future for Echo {
    type Output = io::Result<u64>;

    fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
        // Echo 不存内部引用，实现了 Unpin。get_mut 后可以分开借用 socket 与缓冲区。
        let this = self.get_mut();
        // 每轮给一条连接有限的读写机会。若持续有进展，随后主动排队继续处理。
        for _ in 0..32 {
            let writing = this.start < this.end;
            // mio::net::TcpStream 实现了标准库的 Write 和 Read。
            // write 借用待写切片，read 借用可改写的缓冲区，两条分支都返回 io::Result<usize>。
            let result = if writing {
                this.stream.write(&this.buffer[this.start..this.end])
            } else {
                this.stream.read(&mut this.buffer)
            };
            match result {
                // 非空切片上 write 返回 0 不能当作成功，否则会在同一位置永远重试。
                Ok(0) if writing => return Poll::Ready(Err(ErrorKind::WriteZero.into())),
                Ok(0) => return Poll::Ready(Ok(this.written)), // 读到 EOF，待写区已空。
                Ok(n) if writing => {
                    this.start += n;
                    this.written += n as u64;
                }
                Ok(n) => {
                    this.start = 0;
                    this.end = n;
                }
                Err(e) if e.kind() == ErrorKind::WouldBlock => {
                    // 保存最新一份通知方式，不在等待时反复尝试系统调用。
                    this.waiter = Some(cx.waker().clone());
                    return Poll::Pending;
                }
                Err(e) if e.kind() == ErrorKind::Interrupted => continue,
                Err(e) => return Poll::Ready(Err(e)),
            }
        }
        // 还没遇到 WouldBlock，系统未必再通知，必须自己安排一次继续轮询。
        cx.waker().wake_by_ref();
        Poll::Pending
    }
}
