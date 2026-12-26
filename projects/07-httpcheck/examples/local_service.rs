//! 与 fixtures/services.json 配合的本机样例。
//! 每条连接只处理一次 GET，三个路径分别演示成功、503 和慢响应。

use std::io;
use std::time::Duration;

// 带 Ext 的是扩展 trait。引入后分别能调用 read_line、take 和 write_all，详见导读第 8 节。
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::{TcpListener, TcpStream};
use tokio::time::{sleep, timeout};

/// 把每条连接交给单独的任务。等待慢路径的计时器时，监听循环仍能接收新连接。
#[tokio::main(flavor = "current_thread")]
async fn main() -> io::Result<()> {
    let listener = TcpListener::bind("127.0.0.1:18087").await?;
    println!("样例服务已启动 http://127.0.0.1:18087");
    loop {
        // accept 交出一条新连接和对端地址。只把连接移进任务，监听器仍留给下一轮。
        let (stream, _) = listener.accept().await?;
        // spawn 返回 JoinHandle。此处不保存句柄，任务仍可在运行时中独立继续。
        tokio::spawn(async move {
            // 慢请求的客户端可能已经超时离开。样例只结束这一条连接，继续接受下一条。
            // 外层 Result 表示 5 秒期限，内层 io::Result<()> 表示读写成败。let _ 忽略两层结果。
            let _ = timeout(Duration::from_secs(5), respond(stream)).await;
        });
    }
}

/// 读取至多 4 KiB 的请求头，返回没有正文的响应。只实现本例用到的 HTTP 子集。
async fn respond(mut stream: TcpStream) -> io::Result<()> {
    // AsyncReadExt::take 按值接收 &mut TcpStream，给整次读取共用 4096 字节额度。
    // Tokio 的 BufReader 为它加上缓冲，读完以后本函数仍拥有连接。
    let mut reader = BufReader::new((&mut stream).take(4096));
    let mut line = String::new();
    // AsyncBufReadExt::read_line 追加到 line，等待完成后 ? 取出新增字节数，此处只关心文本。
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
        // 复用容量，先清掉上一次的内容。空行仍有两个字节，读到 0 才表示已无更多输入。
        line.clear();
        if reader.read_line(&mut line).await? == 0 {
            return Ok(());
        }
        if line == "\r\n" {
            break;
        }
    }
    let response = format!("HTTP/1.1 {status}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
    // reader 不再使用，连接可以再次可变借用。AsyncWriteExt::write_all 尝试写完全部字节，
    // 这个尾表达式把等待后得到的 io::Result<()> 原样交给调用方。
    stream.write_all(response.as_bytes()).await
}
