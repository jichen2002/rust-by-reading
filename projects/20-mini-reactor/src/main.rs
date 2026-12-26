//! 只监听本机。先输出实际地址，便于本机客户端或集成测试连接。
use mio::net::TcpListener;
use std::{
    env,
    io::{self, Write},
    net::Ipv4Addr,
    time::Duration,
};

fn main() -> io::Result<()> {
    let mut args = env::args_os().skip(1);
    let usage = || io::Error::new(io::ErrorKind::InvalidInput, "用法：mini-reactor PORT COUNT");
    let (Some(port), Some(count), None) = (args.next(), args.next(), args.next()) else {
        return Err(usage());
    };
    // args_os 给出 OsString。to_str 借出 Option<&str>，遇到无法表示为 UTF-8
    // 的参数时，ok_or_else 才调用 usage。后面的 map_err 统一数字解析失败的诊断。
    let port = port
        .to_str()
        .ok_or_else(usage)?
        .parse::<u16>()
        .map_err(|_| usage())?;
    let count = count
        .to_str()
        .ok_or_else(usage)?
        .parse::<usize>()
        .map_err(|_| usage())?;
    if !(1..=256).contains(&count) {
        return Err(usage());
    }
    // mio 的 bind 需要 SocketAddr，因而 .into() 把 (Ipv4Addr, u16) 转为这个类型。
    // 端口 0 让系统选择端口。服务端用 local_addr() 查询实际地址，再把它打印给客户端。
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, port).into())?;
    let mut out = io::stdout().lock();
    writeln!(out, "{}", listener.local_addr()?)?;
    // 主循环可能阻塞等待连接，先刷新输出，避免客户端还在等地址。
    out.flush()?;

    let bytes = mini_reactor::serve(listener, count, Duration::from_secs(60))?;
    writeln!(out, "connections={count} bytes={bytes}")?;
    out.flush()
}
