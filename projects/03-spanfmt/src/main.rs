//! 入口只负责参数和进程退出状态。解析与显示规则由库中的 Span 提供。

use spanfmt::Span;
use std::io::{self, Write};
use std::process::ExitCode;

// ExitCode 由标准库提供，允许入口自己打印诊断并选择成功或失败状态。
fn main() -> ExitCode {
    let mut args = std::env::args_os().skip(1);
    // 模式要求恰好有一个参数。as_deref 把 Option<OsString> 借成 Option<&OsStr>。
    let arg = args.next();
    // 第一个值暂存在 arg，保证借出的 raw 有来源。第二次 next 必须返回 None。
    // eprintln! 写标准错误，正常输出仍留给换算结果。
    let (Some(raw), None) = (arg.as_deref(), args.next()) else {
        eprintln!("用法：spanfmt <整数和单位，如 90s>");
        return ExitCode::FAILURE;
    };
    // &OsStr 保留系统表示，to_str 再检查能否借成 UTF-8 的 &str。两次绑定都没有复制文本。
    let Some(raw) = raw.to_str() else {
        eprintln!("时长必须是 UTF-8 文本");
        return ExitCode::FAILURE;
    };

    // ::<Span> 在调用处选择目标类型。match 让成功和失败分别拿到内部的值。
    let span = match raw.parse::<Span>() {
        Ok(span) => span,
        Err(error) => {
            eprintln!("{error}");
            return ExitCode::FAILURE;
        }
    };
    // {span} 使用 Display。只关心写失败的分支时，if let 可以省去成功分支。
    if let Err(error) = writeln!(io::stdout().lock(), "{span}") {
        eprintln!("写入失败：{error}");
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}
