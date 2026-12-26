//! 使用真实回环连接和端口 0。先验证一条连接的等待不会冻结另一条，再检查字节完整性。
use std::{
    io::{BufRead, BufReader, Read, Write},
    net::{Shutdown, SocketAddr, TcpStream},
    process::{Command, Stdio},
    thread,
    time::Duration,
};

const LIMIT: Duration = Duration::from_secs(5);

fn connect(address: SocketAddr) -> TcpStream {
    // 客户端用标准库的阻塞式 TcpStream。连接超时只管建立连接，随后另设读写超时。
    let stream = TcpStream::connect_timeout(&address, LIMIT).unwrap();
    stream.set_read_timeout(Some(LIMIT)).unwrap();
    stream.set_write_timeout(Some(LIMIT)).unwrap();
    stream
}

#[test]
fn slow_connection_does_not_block_another_client() {
    let mut server = Command::new(env!("CARGO_BIN_EXE_mini-reactor"))
        .args(["0", "2"])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    // 从子进程取走标准输出，先通过 BufRead::read_line 读地址。
    // 若一开始就 wait_with_output，会等服务退出，而服务还在等测试发起连接。
    let mut output = BufReader::new(server.stdout.take().unwrap());
    let mut line = String::new();
    output.read_line(&mut line).unwrap();
    let address = line.trim().parse().unwrap();

    let mut slow = connect(address);
    // 先完成第一条连接的一轮读写，保留写半边，确保服务仍在等后续数据。
    slow.write_all(b"a").unwrap();
    let mut first = [0];
    slow.read_exact(&mut first).unwrap();
    assert_eq!(&first, b"a");

    let mut other = connect(address);
    let sample = include_bytes!("../fixtures/message.txt");
    other.write_all(sample).unwrap();
    // 半关闭只结束发送方向，服务能读到 EOF。接收方向仍要读完回显。
    other.shutdown(Shutdown::Write).unwrap();
    let mut data = Vec::new();
    other.read_to_end(&mut data).unwrap();
    assert_eq!(data, sample);

    slow.write_all(b"b").unwrap();
    slow.shutdown(Shutdown::Write).unwrap();
    data.clear();
    slow.read_to_end(&mut data).unwrap();
    assert_eq!(data, b"b");
    line.clear();
    output.read_to_string(&mut line).unwrap();
    let result = server.wait_with_output().unwrap();
    assert!(result.status.success() && result.stderr.is_empty());
    assert_eq!(line, format!("connections=2 bytes={}\n", sample.len() + 2));
}

#[test]
fn echoes_binary_larger_than_a_poll_budget() {
    let listener = mio::net::TcpListener::bind("127.0.0.1:0".parse().unwrap()).unwrap();
    let address = listener.local_addr().unwrap();
    let server = thread::spawn(move || mini_reactor::serve(listener, 1, LIMIT));
    let mut socket = connect(address);
    // try_clone 新建一个指向同一条 TCP 连接的句柄。一个移给发送线程，一个留下接收。
    let mut writer = socket.try_clone().unwrap();
    // 边写边读，避免两边的 TCP 发送缓冲区同时写满。包含 0 和非法 UTF-8。
    // cycle 重复遍历 256 种字节，take 把无限迭代限制在 512 KiB，collect 才收集为 Vec<u8>。
    let bytes = (0..=255u8).cycle().take(512 * 1024).collect::<Vec<_>>();
    let sent = thread::spawn(move || {
        writer.write_all(&bytes).unwrap();
        writer.shutdown(Shutdown::Write).unwrap();
        bytes
    });
    let mut echoed = Vec::new();
    socket.read_to_end(&mut echoed).unwrap();
    assert_eq!(echoed, sent.join().unwrap());
    // 外层 unwrap 确认线程正常返回，内层 unwrap 取得 serve 返回的 io::Result<u64> 中的字节数。
    assert_eq!(server.join().unwrap().unwrap(), echoed.len() as u64);
}

#[test]
fn rejects_invalid_arguments_without_opening_a_listener() {
    for args in [vec![], vec!["0", "0"], vec!["65536", "1"], vec!["0", "257"]] {
        let out = Command::new(env!("CARGO_BIN_EXE_mini-reactor"))
            .args(args)
            .output()
            .unwrap();
        assert!(!out.status.success());
        assert!(out.stdout.is_empty() && !out.stderr.is_empty());
    }
}
