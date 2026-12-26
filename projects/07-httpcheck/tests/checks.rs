//! 每个测试由操作系统分配一个空闲的本机端口。由服务端控制哪一条连接先得到响应，
//! 能直接观察并发、补位和取消，不用从总耗时反推任务调度顺序。

use std::future::pending;
use std::time::Duration;

use httpcheck::{Batch, Config, Outcome, run};
use reqwest::StatusCode;
use serde_json::json;
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::{TcpListener, TcpStream};
use tokio::time::timeout;

const DEADLINE: Duration = Duration::from_secs(5);

/// 用端口 0 请求系统分配可用端口。监听器始终由当前测试持有，避免先找再绑定的竞争。
async fn local() -> TcpListener {
    TcpListener::bind("127.0.0.1:0").await.unwrap()
}

/// 每个服务的名字也作路径。测试与 CLI 走同一个配置解析入口。
fn config(listener: &TcpListener, limit: usize, ms: u32, names: &[&str]) -> Config {
    let address = listener.local_addr().unwrap();
    // names.iter() 借出切片里的 &str，所以 name 是 &&str。json! 构造拥有数据的 Value，
    // collect 收齐后 services 是 Vec<serde_json::Value>，不再引用 names。
    let services: Vec<_> = names
        .iter()
        .map(|name| json!({"name": name, "url": format!("http://{address}/{name}")}))
        .collect();
    let text = json!({"concurrency": limit, "timeout_ms": ms, "services": services});
    Config::parse(&text.to_string()).unwrap()
}

/// 读完一次 GET 的请求头，保留连接，由各测试决定何时响应。
async fn accept(listener: &TcpListener) -> (String, TcpStream) {
    let (mut stream, _) = listener.accept().await.unwrap();
    // AsyncBufReadExt::lines 取走读取器，按行给出不带换行符的字符串。
    // next_line().await 得到 io::Result<Option<String>>。两次 unwrap 分别要求读取成功且尚未结束。
    let mut lines = BufReader::new(&mut stream).lines();
    let first = lines.next_line().await.unwrap().unwrap();
    // nth(1) 跳过方法名，借到路径。返回前要用 to_owned 复制成独立于 first 的 String。
    let path = first.split_whitespace().nth(1).unwrap();
    while !lines.next_line().await.unwrap().unwrap().is_empty() {}
    (path.to_owned(), stream)
}

async fn reply(mut stream: TcpStream, status: &str) {
    let response = format!("HTTP/1.1 {status}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
    // AsyncWriteExt 为 TCP 连接提供异步 write_all。这里要求整份响应成功写出。
    stream.write_all(response.as_bytes()).await.unwrap();
}

// #[tokio::test] 为这个异步测试建立运行时，默认在当前线程推进任务。
#[tokio::test]
async fn admits_two_then_reuses_one_slot_and_restores_order() {
    let listener = local().await;
    let config = config(&listener, 2, 20_000, &["first", "second", "third"]);
    let server = async {
        // 前两个请求都必须抵达，且没有收到响应前，第三个不能进来。
        let a = accept(&listener).await;
        let b = accept(&listener).await;
        // a.0 是请求路径，a.1 是连接。按路径辨认两个元组，避免假设 TCP 连接的到达顺序。
        let (first, second) = if a.0 == "/first" { (a, b) } else { (b, a) };
        assert_eq!(first.0, "/first");
        assert_eq!(second.0, "/second");
        assert!(
            timeout(Duration::from_millis(50), listener.accept())
                .await
                .is_err()
        );

        // 第二个先得到响应。第一个仍在等时，第三个就应顶上空位。
        reply(second.1, "503 Service Unavailable").await;
        let (path, third) = accept(&listener).await;
        assert_eq!(path, "/third");
        reply(third, "204 No Content").await;
        reply(first.1, "200 OK").await;
    };
    // pending 永远不会发出停止信号。join! 在一个任务里同时推进客户端与测试服务。
    let (batch, ()) = timeout(DEADLINE, async {
        tokio::join!(run(config, pending()), server)
    })
    .await
    .expect("如果串行请求或按提交顺序阻塞等待，这个测试就无法完成");
    let Batch::Finished(reports) = batch.unwrap() else {
        panic!("不应取消");
    };
    assert_eq!(reports.len(), 3);
    // zip 按位置配对，较短一侧用尽就停。前面的长度断言同时排除了少行和多行。
    for (report, expected) in
        reports
            .iter()
            .zip(["first\tOK 200", "second\tHTTP 503", "third\tOK 204"])
    {
        let line = report.to_string();
        assert_eq!(
            line,
            format!("{expected}\t{} ms", report.elapsed.as_millis())
        );
    }
    assert!(reports[0].healthy() && !reports[1].healthy() && reports[2].healthy());
}

#[tokio::test]
async fn status_is_available_before_the_response_body() {
    let listener = local().await;
    let config = config(&listener, 1, 20_000, &["headers"]);
    let server = async {
        let (_, mut stream) = accept(&listener).await;
        // 宣告正文长度，但故意不发送正文。把连接留到两个 Future 都完成之后再释放。
        stream
            .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 10\r\n\r\n")
            .await
            .unwrap();
        stream
    };
    // _connection 仍然绑定连接，开头的下划线只表示后文不直接用它。
    let (batch, _connection) = timeout(DEADLINE, async {
        tokio::join!(run(config, pending()), server)
    })
    .await
    .expect("收到响应头就应返回，不应等待正文");
    let Batch::Finished(reports) = batch.unwrap() else {
        panic!("不应取消");
    };
    assert_eq!(reports.len(), 1);
    assert!(matches!(reports[0].outcome, Outcome::Http(StatusCode::OK)));
}

#[tokio::test]
async fn preserves_redirect_and_distinguishes_disconnect_from_timeout() {
    let listener = local().await;
    let config = config(&listener, 1, 300, &["redirect", "drop", "slow"]);
    let server = async {
        let (_, first) = accept(&listener).await;
        reply(first, "302 Found\r\nLocation: /should-not-follow").await;
        let (path, second) = accept(&listener).await;
        assert_eq!(path, "/drop");
        drop(second);
        // 保留最后一条连接但不发响应头，等客户端超时后关闭连接。
        let (path, mut third) = accept(&listener).await;
        assert_eq!(path, "/slow");
        // AsyncReadExt::read 尝试填充一字节缓冲区，成功读到 0 字节表明对端已结束发送。
        assert_eq!(third.read(&mut [0]).await.unwrap(), 0);
    };
    let (batch, ()) = timeout(DEADLINE, async {
        tokio::join!(run(config, pending()), server)
    })
    .await
    .unwrap();
    let Batch::Finished(reports) = batch.unwrap() else {
        panic!("不应取消");
    };
    assert!(matches!(
        reports[0].outcome,
        Outcome::Http(StatusCode::FOUND)
    ));
    assert!(matches!(reports[1].outcome, Outcome::Network(_)));
    assert!(matches!(reports[2].outcome, Outcome::Timeout));
    assert!(reports.iter().all(|report| !report.healthy()));
}

#[tokio::test]
async fn cancellation_closes_the_active_request_and_discards_queued_work() {
    let listener = local().await;
    let config = config(&listener, 1, 20_000, &["done", "active", "queued"]);
    let mut active = None;
    // 借用测试自身的局部变量。让信号在第二个请求已经发出时就绪。
    let stop = async {
        let (_, stream) = accept(&listener).await;
        reply(stream, "200 OK").await;
        let (path, stream) = accept(&listener).await;
        assert_eq!(path, "/active");
        active = Some(stream);
        Ok(())
    };
    let batch = timeout(DEADLINE, run(config, stop)).await.unwrap().unwrap();
    assert!(matches!(batch, Batch::Cancelled));
    // 即使第一项已完成，也没有半份报告。第二条连接关闭，第三条没有建立。
    let mut stream = active.unwrap();
    assert_eq!(
        timeout(DEADLINE, stream.read(&mut [0]))
            .await
            .unwrap()
            .unwrap(),
        0
    );
    assert!(
        timeout(Duration::from_millis(50), listener.accept())
            .await
            .is_err()
    );
}

#[tokio::test]
async fn already_ready_signal_wins_even_before_first_request() {
    let listener = local().await;
    let config = config(&listener, 1, 300, &["unused"]);
    let batch = run(config, async { Ok(()) }).await.unwrap();
    assert!(matches!(batch, Batch::Cancelled));
    assert!(
        timeout(Duration::from_millis(50), listener.accept())
            .await
            .is_err()
    );
}

#[tokio::test]
async fn cli_uses_status_to_choose_exit_code_and_keeps_stderr_empty() {
    use std::fs::{self, File};
    use std::io::Write;
    use std::process::{self, Command};

    let listener = local().await;
    let address = listener.local_addr().unwrap();
    let text = json!({
        "concurrency": 1,
        "timeout_ms": 2000,
        "services": [{"name": "demo", "url": format!("http://{address}/ok")}]
    });
    // 每次测试独占一份配置。create_new 避免覆盖其他进程创建的文件。
    let path = std::env::temp_dir().join(format!(
        "httpcheck-{}-{}.json",
        process::id(),
        address.port()
    ));
    File::create_new(&path)
        .unwrap()
        .write_all(text.to_string().as_bytes())
        .unwrap();
    for (status, expected, code) in [
        ("200 OK", "OK 200", 0),
        ("503 Service Unavailable", "HTTP 503", 1),
    ] {
        let input = path.clone();
        // Command::output 会阻塞调用线程，将它交给阻塞线程池，本线程继续收请求。
        // move 交出克隆的 PathBuf，原路径下一轮还要用。env! 在编译时取得 Cargo 提供的程序路径。
        let child = tokio::task::spawn_blocking(move || {
            Command::new(env!("CARGO_BIN_EXE_httpcheck"))
                .arg(input)
                .output()
                .unwrap()
        });
        let (_, stream) = timeout(DEADLINE, accept(&listener)).await.unwrap();
        reply(stream, status).await;
        // await 得到 Result<Output, JoinError>，取出 Output 后还要单独判断子进程的退出码。
        let output = child.await.unwrap();
        assert_eq!(output.status.code(), Some(code));
        assert!(output.stderr.is_empty());
        let line = String::from_utf8(output.stdout).unwrap();
        let ms = line
            .strip_prefix(&format!("demo\t{expected}\t"))
            .unwrap()
            .strip_suffix(" ms\n")
            .unwrap();
        assert!(ms.parse::<u128>().is_ok());
    }
    fs::remove_file(path).unwrap();
}
