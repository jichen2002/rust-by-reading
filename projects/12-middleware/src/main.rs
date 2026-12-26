//! 对同一批路径选择静态或动态分发，两者复用完全相同的 replay。
use middleware::{Endpoint, replay, stack};
use std::{env, io};

fn main() -> io::Result<()> {
    let mut args = env::args_os().skip(1);
    let mode = args.next();
    let input = io::stdin().lock();
    let output = io::stdout().lock();
    match (mode.as_deref().and_then(|s| s.to_str()), args.next()) {
        (Some("static"), None) => replay(&mut stack(), input, output),
        (Some("dynamic"), None) => {
            // Box 拥有整个服务链。&mut *service 先解引用，再取 trait 对象的可变引用。
            let mut service: Box<Endpoint> = Box::new(stack());
            replay(&mut *service, input, output)
        }
        _ => Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "用法：middleware static|dynamic",
        )),
    }
}
