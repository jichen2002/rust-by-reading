//! 对同一批路径选择静态或动态分发，两者复用完全相同的 replay。
use middleware::{Endpoint, replay, stack};
use std::{env, io};

fn main() -> io::Result<()> {
    // args_os 保留原始系统字符串，跳过程序名后，next 返回 Option<OsString>。
    let mut args = env::args_os().skip(1);
    let mode = args.next();
    let input = io::stdin().lock();
    let output = io::stdout().lock();
    // as_deref 从 mode 中借出 &OsStr。and_then 只在有值时调用 to_str，
    // 非 UTF-8 与缺参数都得到 None。元组的第二项检查是否多传了参数。
    match (mode.as_deref().and_then(|s| s.to_str()), args.next()) {
        // 暂时借用 stack() 生成的具体服务，处理完整个输入后才销毁它。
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
