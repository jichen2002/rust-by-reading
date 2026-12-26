//! 用 event! 接受任意数量的命名字段，普通函数负责 JSON 编码与输出。
//! 宏展开后只调用一次 emit。先看规则中的 $name 和 $value 怎么成对出现。

use std::fmt::Display;
use std::io::{self, Write};

/// 级别在编译时由变体名确定。消息和字段值仍然可以来自运行时。
pub enum Level {
    Info,
    Warn,
}

/// 每个字段用一对字符串表示。字段名借用源码中的标识符，字段值只借用到写出为止。
/// 这个函数要公开，才能从其他 crate 的宏展开位置调用。
pub fn emit(
    out: &mut impl Write,
    level: Level,
    message: &str,
    fields: &[(&str, &dyn Display)],
) -> io::Result<()> {
    let level = match level {
        Level::Info => "INFO",
        Level::Warn => "WARN",
    };
    // 同一条日志可以有重名字段。用数组保存 (名称, 文本)，按传入顺序输出。
    let pairs: Vec<_> = fields
        .iter()
        .map(|(key, value)| (*key, value.to_string()))
        .collect();
    // 三元组序列化成一个 JSON 数组。编码器转义换行，一条日志始终只占一行。
    serde_json::to_writer(&mut *out, &(level, message, pairs))?;
    writeln!(out)
}

/// 写入一条事件。字段可以省略，末尾可以有逗号，返回写入的 IO 结果。
///
/// ```
/// let mut bytes = Vec::new();
/// logmacro::event!(&mut bytes, Info, "开始", port = 80)?;
/// assert_eq!(bytes, "[\"INFO\",\"开始\",[[\"port\",\"80\"]]]\n".as_bytes());
/// # Ok::<(), std::io::Error>(())
/// ```
///
/// 字段名必须是标识符。这里的字符串字面量无法匹配 ident。
///
/// ```compile_fail
/// let mut bytes = Vec::new();
/// logmacro::event!(&mut bytes, Info, "开始", "port" = 80).unwrap();
/// ```
#[macro_export]
macro_rules! event {
    // 每轮都从逗号开始，依次接收一个名字、等号和一个表达式。最后还允许单独一个逗号。
    ($out:expr, $level:ident, $message:expr $(, $name:ident = $value:expr)* $(,)?) => {
        $crate::emit(
            $out,
            $crate::Level::$level,
            $message,
            // stringify! 取字段名的拼写。每个字段值表达式只出现一次，取引用而不拿走值。
            &[$((::core::stringify!($name), &($value) as &dyn ::core::fmt::Display)),*],
        )
    };
}
