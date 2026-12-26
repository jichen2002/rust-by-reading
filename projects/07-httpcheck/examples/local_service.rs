//! 与 fixtures/services.json 配合的本机样例。
//! 每条连接只处理一次 GET，三个路径分别演示成功、503 和慢响应。

use std::io;
use std::time::Duration;

use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::{TcpListener, TcpStream};
use tokio::time::{sleep, timeout};

/// 把每条连接交给单独的任务。等待慢路径的计时器时，监听循环仍能接收新连接。
#[tokio::main(flavor = "current_thread")]
async fn main() -> io::Result<()> {
    let listener = TcpListener::bind("127.0.0.1:18087").await?;
    println!("样例服务已启动 http://127.0.0.1:18087");
    loop {
        let (stream, _) = listener.accept().await?;
        tokio::spawn(async move {
            // 慢请求的客户端可能已经超时离开。样例只结束这一条连接，继续接受下一条。
            let _ = timeout(Duration::from_secs(5), respond(stream)).await;
        });
    }
}

/// 读取至多 4 KiB 的请求头，返回没有正文的响应。只实现本例用到的 HTTP 子集。
async fn respond(mut stream: TcpStream) -> io::Result<()> {
    // take 限制读取量。把 &mut stream 交给读取器，稍后仍由本函数写入同一条连接。
    let mut reader = BufReader::new((&mut stream).take(4096));
    let mut line = String::new();
    reader.read_line(&mut line).await?;
    let status = match line.trim_end() {
        "GET /ok HTTP/1.1" => "200 OK",
        "GET /unavailable HTTP/1.1" => "503 Service Unavailable",
        "GET /slow HTTP/1.1" => {
            sleep(Duration::from_secs(2)).await;
            "200 OK"
        }
        _ => "404 Not Found",
    };
    // 请求头以空行结束。如果对端提前关闭或长度超过限制，直接结束。
    loop {
        line.clear();
        if reader.read_line(&mut line).await? == 0 {
            return Ok(());
        }
        if line == "\r\n" {
            break;
        }
    }
    let response = format!("HTTP/1.1 {status}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
    stream.write_all(response.as_bytes()).await
}
