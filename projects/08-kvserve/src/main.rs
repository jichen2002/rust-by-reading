//! 入口只处理配置、启动顺序和退出信号。单线程的异步执行器负责网络，
//! 同步文件写入另有一条专用线程。顺着 `Server::serve` 进入服务内部。

use kvserve::Server;
use std::{env, io, net::Ipv4Addr};
use tokio::net::TcpListener;

/// 启动方式为 `kvserve LOG [PORT]`。传 0 时让操作系统选择未被占用的端口。
// Tokio 的属性宏生成同步入口，创建运行时并驱动下面的 async 函数。
#[tokio::main(flavor = "current_thread")]
async fn main() -> io::Result<()> {
    // 文件名在某些平台上可以不是 UTF-8，因此保留 OsString，只对端口做文本解析。
    let mut args = env::args_os().skip(1);
    // || 表示不接收参数的闭包。它没有捕获外部变量，可以复制给多个 ok_or_else，遇到 None 才创建错误。
    let usage = || io::Error::new(io::ErrorKind::InvalidInput, "用法：kvserve LOG [PORT]");
    let path = args.next().ok_or_else(usage)?;
    // 只有省略端口才用 3000。显式提供时，to_str 的 None 和 parse 的 Err 都映射为用法错误。
    // map_err 的闭包用 _ 忽略整数解析的具体错误，成功则保留 u16 端口。
    let port = match args.next() {
        Some(arg) => arg
            .to_str()
            .ok_or_else(usage)?
            .parse::<u16>()
            .map_err(|_| usage())?,
        None => 3000,
    };
    if args.next().is_some() {
        return Err(usage());
    }

    // 此时尚未处理请求，可以同步重放。损坏的日志不会变成一个对外可见的空数据库。
    let server = Server::open(&path)?;
    // LOCALHOST 是 127.0.0.1。端口传 0 时，绑定后再通过 local_addr 查询系统实际分配的端口。
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, port)).await?;
    println!("http://{}", listener.local_addr()?);
    // 传入等待信号的 Future。监听失败也会触发关闭，清理结束后把错误交还给进程。
    server.serve(listener, tokio::signal::ctrl_c()).await
}
