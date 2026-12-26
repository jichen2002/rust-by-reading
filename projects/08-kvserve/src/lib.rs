//! 单机键值服务。先读 [`Server::open`] 与 [`Server::serve`]，再沿 PUT 请求进入
//! `web` 的 HTTP 处理函数、`store` 的执行循环，最后到 `journal` 的日志追加。
//!
//! 每次启动只打开一份日志。存储线程独占文件和键值表，网络侧仅持有命令发送端。

mod journal;
mod store;
mod web;

use journal::Journal;
use std::{future::Future, io, path::Path, thread};
use tokio::{
    net::TcpListener,
    sync::{mpsc, oneshot},
};

/// 重放完成、尚未接收请求的数据库。启动服务会移动整个值，防止一库启动两次。
pub struct Server {
    store: store::Store<Journal>,
}

impl Server {
    /// 独占打开或创建日志，并按文件顺序重建内存表。
    ///
    /// 这是同步操作，适合放在程序启动阶段。文件被占用或任意记录损坏都会返回错误。
    pub fn open(path: impl AsRef<Path>) -> io::Result<Self> {
        // impl AsRef<Path> 可以是 &OsString 或 &PathBuf，as_ref() 只借出 &Path，无须复制路径。
        let (journal, entries) = Journal::open(path.as_ref())?;
        Ok(Self {
            store: store::Store { entries, journal },
        })
    }

    /// 接收 HTTP 请求，直到 `stop` 完成或存储线程意外退出。
    ///
    /// 调用者决定用 Ctrl+C 还是别的事件触发关闭。正常返回前会等所有在途请求结束，
    /// 让存储线程读空队列并回收线程。信号监听失败、日志写入失败和线程 panic 都会作为错误返回。
    pub async fn serve(
        self,
        listener: TcpListener,
        stop: impl Future<Output = io::Result<()>> + Send + 'static,
    ) -> io::Result<()> {
        // 有界 mpsc 允许多方发送，只有一个接收端。队列满时发送任务异步等待。
        // run 要求 Receiver<Message>，因此编译器能反推出通道元素是 store::Message。
        let (tx, rx) = mpsc::channel(64);
        // 这个 oneshot 只通知线程结束。真正的运行结果由 join 取回。
        let (done, finished) = oneshot::channel();
        // move 把存储、接收端和退出通知发送端交给 OS 线程。spawn 失败会返回 IO 错误。
        let worker = thread::Builder::new()
            .name("kv-store".into())
            .spawn(move || {
                let result = self.store.run(rx);
                let _ = done.send(());
                result
            })?;

        // select! 等待两个 Future，任一就绪就开始关闭。线程 panic 会丢弃 done，finished 也会就绪。
        // Axum 要求关闭 Future 的输出是 ()，用另一条一次性通道把信号错误留到清理后处理。
        let (notify, reason) = oneshot::channel();
        let shutdown = async move {
            // result 是 io::Result<()>。_ 连同错误一起忽略 finished 的值，稍后由 join 核实线程结果。
            let result = tokio::select! {
                signal = stop => signal,
                _ = finished => Ok(()),
            };
            let _ = notify.send(result);
        };
        // tx 移入路由。正常关闭时，所有发送端释放且队列排空，存储循环结束。存储错误会让它提前退出。
        let served = axum::serve(listener, web::router(tx))
            .with_graceful_shutdown(shutdown)
            .await;

        // join 是阻塞操作。先回收线程，再检查服务结果，避免提前 ? 遗留后台线程。
        // 三层结果分别对应阻塞任务、OS 线程和存储循环。
        let stored = tokio::task::spawn_blocking(move || worker.join())
            .await
            .map_err(io::Error::other)?
            .map_err(|_| io::Error::other("存储线程发生 panic"))?;
        stored?;
        served?;
        // 外层 Result 表示通知能否送达，内层才是停止信号本身的结果。
        reason.await.map_err(io::Error::other)?
    }
}
