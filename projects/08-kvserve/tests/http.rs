//! 每个测试占用独立临时目录和操作系统分配的本地端口，实际经过 TCP、Axum、
//! 命令队列、存储线程与文件。用一次性信号代替终端的 Ctrl+C，以便明确等待退出。

use kvserve::Server;
use std::{fs, io, net::SocketAddr, path::Path, time::Duration};
use tempfile::tempdir;
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
    sync::oneshot,
    task::JoinHandle,
    time::timeout,
};

const LIMIT: Duration = Duration::from_secs(10);
// include_str! 编译时嵌入 UTF-8 样本，运行时对比整条日志，包括转义字符和末尾换行。
const JOURNAL: &str = include_str!("../fixtures/journal.txt");
const VALUE: &str = include_str!("../fixtures/value.txt");

struct Running {
    address: SocketAddr,
    stop: oneshot::Sender<()>,
    task: JoinHandle<io::Result<()>>,
}

impl Running {
    /// bind 在返回前就建立监听，无须用固定延时猜测服务何时就绪。
    async fn start(path: &Path) -> Self {
        let server = Server::open(path).unwrap();
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let (stop, signal) = oneshot::channel();
        // spawn 接管服务 Future，返回 JoinHandle<io::Result<()>>。信号接收端由 async move 持有。
        let task =
            tokio::spawn(server.serve(
                listener,
                async move { signal.await.map_err(io::Error::other) },
            ));
        Self {
            address,
            stop,
            task,
        }
    }

    /// join 成功后立即重开同一日志，也能验证旧存储线程已释放文件锁。
    async fn shutdown(self) {
        self.stop.send(()).unwrap();
        // 三次 expect 依次检查 timeout 的期限、JoinHandle 的任务结果、serve 自己的 IO 结果。
        timeout(LIMIT, self.task)
            .await
            .expect("等待关闭超时")
            .expect("服务任务 panic")
            .expect("服务报告存储错误");
    }

    /// 只解析本例使用的 HTTP/1.1 状态码及响应体。关闭连接用来标记响应结束。
    async fn request(&self, method: &str, key: &str, body: &[u8]) -> (u16, String) {
        timeout(LIMIT, async {
            let mut socket = TcpStream::connect(self.address).await.unwrap();
            // 字符串行尾的反斜杠会略过源码换行和下一行缩进。HTTP 行尾由显式的 \r\n 决定。
            let header = format!(
                "{method} /kv/{key} HTTP/1.1\r\nHost: localhost\r\n\
                 Connection: close\r\nContent-Length: {}\r\n\r\n",
                body.len()
            );
            // AsyncWriteExt::write_all 等待每段写完。AsyncReadExt::read_to_string 读到 EOF，
            // 因而请求头指定 Connection: close，让服务端在这一条响应后关闭连接。
            socket.write_all(header.as_bytes()).await.unwrap();
            socket.write_all(body).await.unwrap();
            let mut raw = String::new();
            socket.read_to_string(&mut raw).await.unwrap();
            // split_once 只切第一个空行，正文仍可包含空行。两个切片都借自 raw，返回时复制出独立正文。
            let (header, body) = raw.split_once("\r\n\r\n").unwrap();
            // nth(1) 取状态行的第二个词，返回类型 (u16, String) 把 parse 的目标限定为 u16。
            let status = header.split_whitespace().nth(1).unwrap().parse().unwrap();
            (status, body.to_owned())
        })
        .await
        .expect("请求未及时收到回执")
    }
}

#[tokio::test]
async fn put_get_restart_delete_restart() {
    // tempfile::tempdir() 成功时交回 TempDir 守卫。dir.path() 只借出 &Path，join 构造独立的 PathBuf。
    // 让 dir 存活到三轮服务都结束，再由守卫析构尝试删除目录和日志。
    let dir = tempdir().unwrap();
    let path = dir.path().join("data.log");
    let app = Running::start(&path).await;
    assert_eq!(app.request("PUT", "poem", VALUE.as_bytes()).await.0, 204);
    assert_eq!(app.request("GET", "poem", b"").await, (200, VALUE.into()));
    // 日志样本来自真实请求。GET 与未命中的 DELETE 都不应追加记录。
    assert_eq!(app.request("DELETE", "unknown", b"").await.0, 404);
    app.shutdown().await;
    assert_eq!(fs::read_to_string(&path).unwrap(), JOURNAL);

    let app = Running::start(&path).await;
    assert_eq!(app.request("GET", "poem", b"").await, (200, VALUE.into()));
    assert_eq!(app.request("DELETE", "poem", b"").await.0, 204);
    app.shutdown().await;

    let app = Running::start(&path).await;
    assert_eq!(app.request("GET", "poem", b"").await.0, 404);
    app.shutdown().await;
}

#[tokio::test]
async fn overwritten_unicode_and_empty_values_survive_restart() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("data.log");
    let app = Running::start(&path).await;
    let key = "%E8%AF%97"; // “诗”的 UTF-8 字节经 URL 百分号编码。
    let value = "一行\r\n\"带引号\"\t\\\0🌱";
    assert_eq!(app.request("PUT", key, b"old").await.0, 204);
    assert_eq!(app.request("PUT", key, value.as_bytes()).await.0, 204);
    assert_eq!(app.request("PUT", "empty", b"").await.0, 204);
    app.shutdown().await;

    let app = Running::start(&path).await;
    assert_eq!(app.request("GET", key, b"").await, (200, value.into()));
    assert_eq!(app.request("GET", "empty", b"").await, (200, String::new()));
    app.shutdown().await;
}

#[tokio::test]
async fn invalid_requests_leave_no_history() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("data.log");
    let app = Running::start(&path).await;
    assert_eq!(app.request("PUT", "a%2Fb", b"x").await.0, 400);
    assert_eq!(app.request("PUT", &"x".repeat(257), b"x").await.0, 400);
    assert_eq!(app.request("PUT", "a", &[0xff]).await.0, 400);
    // vec![值; 数量] 生成装满同一字节的 Vec<u8>。下方 ..65_536 排除右端点，借出恰好 64 KiB。
    let large = vec![b'x'; 65_537];
    assert_eq!(app.request("PUT", "a", &large).await.0, 413);
    assert_eq!(fs::metadata(&path).unwrap().len(), 0);
    // 刚好到上限的键和值合法。
    let key = "x".repeat(256);
    assert_eq!(app.request("PUT", &key, &large[..65_536]).await.0, 204);
    app.shutdown().await;
}

#[tokio::test]
async fn concurrent_writes_produce_a_replayable_log() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("data.log");
    let app = Running::start(&path).await;
    // 三个 Future 并发推进。测试只关心各自得到确认，不假设入队的先后顺序。
    let (a, b, c) = tokio::join!(
        app.request("PUT", "a", b"A"),
        app.request("PUT", "b", b"B"),
        app.request("PUT", "c", b"C"),
    );
    assert_eq!((a.0, b.0, c.0), (204, 204, 204));
    app.shutdown().await;
    let app = Running::start(&path).await;
    for (key, value) in [("a", "A"), ("b", "B"), ("c", "C")] {
        assert_eq!(app.request("GET", key, b"").await, (200, value.into()));
    }
    app.shutdown().await;
}

#[tokio::test]
async fn a_failed_stop_signal_is_reported_after_cleanup() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("data.log");
    let server = Server::open(&path).unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let failed = async { Err(io::Error::other("无法监听停止信号")) };
    let error = timeout(LIMIT, server.serve(listener, failed))
        .await
        .unwrap()
        .unwrap_err();
    assert_eq!(error.to_string(), "无法监听停止信号");
    // 错误送回调用者之前，存储线程也必须释放文件锁。
    assert!(Server::open(&path).is_ok());
}

#[tokio::test]
async fn shutdown_waits_for_an_accepted_put_to_finish() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("data.log");
    let app = Running::start(&path).await;
    timeout(LIMIT, async {
        let mut socket = TcpStream::connect(app.address).await.unwrap();
        // 100 Continue 说明服务已经接手这次请求，正在等正文。此时再要求关闭。
        socket.write_all(b"PUT /kv/x HTTP/1.1\r\nHost: localhost\r\nExpect: 100-continue\r\nConnection: close\r\nContent-Length: 3\r\n\r\n").await.unwrap();
        // [0; 25] 是固定长度数组。read_exact 要求完整填满，长度由预期的临时响应决定。
        let mut interim = [0; 25];
        socket.read_exact(&mut interim).await.unwrap();
        assert_eq!(&interim, b"HTTP/1.1 100 Continue\r\n\r\n");
        app.stop.send(()).unwrap();
        let mut task = app.task;
        // 只把句柄借给 timeout。短期限结束后，补完正文还能再次 await 同一任务，核实服务确实退出。
        assert!(timeout(Duration::from_millis(50), &mut task).await.is_err());
        socket.write_all(b"yes").await.unwrap();
        let mut response = String::new();
        socket.read_to_string(&mut response).await.unwrap();
        assert!(response.starts_with("HTTP/1.1 204 "), "{response}");
        task.await.unwrap().unwrap();
    }).await.expect("在途请求或服务关闭超时");

    let restarted = Running::start(&path).await;
    assert_eq!(
        restarted.request("GET", "x", b"").await,
        (200, "yes".into())
    );
    restarted.shutdown().await;
}

#[test]
fn corrupted_history_blocks_startup_and_is_preserved() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("data.log");
    for (content, number) in [
        (include_str!("../fixtures/broken.txt").to_owned(), 1), // 合法 JSON，内容已变
        (JOURNAL.trim_end().to_owned(), 1),                     // 缺失提交行的结尾
        (format!("{JOURNAL}{JOURNAL}"), 2),                     // 重复序号
        (format!("{JOURNAL}2\tbad"), 2),                        // 只写了半行
    ] {
        fs::write(&path, &content).unwrap();
        // err() 把 Result 转成 Option<io::Error>。expect 只要求取到错误，无须 Server 实现 Debug。
        let err = Server::open(&path).err().expect("损坏日志不应被接受");
        assert_eq!(err.kind(), io::ErrorKind::InvalidData);
        assert!(err.to_string().contains(&format!("第 {number} 行")));
        assert_eq!(fs::read_to_string(&path).unwrap(), content);
    }
}

#[test]
fn second_writer_must_wait_until_the_first_has_exited() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("data.log");
    let exclusive = Server::open(&path).unwrap();
    assert!(Server::open(&path).is_err());
    drop(exclusive);
    assert!(Server::open(&path).is_ok());
}
