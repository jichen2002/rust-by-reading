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
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, port).into())?;
    let mut out = io::stdout().lock();
    writeln!(out, "{}", listener.local_addr()?)?;
    out.flush()?;

    let bytes = mini_reactor::serve(listener, count, Duration::from_secs(60))?;
    writeln!(out, "connections={count} bytes={bytes}")?;
    out.flush()
}
