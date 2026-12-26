//! 把「非负整数 + 一个单位」读成毫秒数，再用分钟、秒、毫秒显示。
//! 先看 Span 怎样保存值，再看 FromStr 和 Display 怎样把它接入标准库。

use std::fmt::{self, Display, Formatter};
use std::str::FromStr;

// 常量的类型是 u64，两处运算使用同一套单位换算。
const SECOND: u64 = 1_000;
const MINUTE: u64 = 60 * SECOND;

/// 一段非负时长。元组结构体只有一个字段，外部代码通过解析构造它。
/// derive 按字段生成实现。Debug 用于 {:?}，PartialEq 提供 == 和 !=，
/// Eq 额外承诺每个值都与自身相等。这里唯一的 u64 字段满足这些约束。
#[derive(Debug, PartialEq, Eq)]
pub struct Span(u64);

impl Span {
    /// 共享借用时长，返回内部毫秒数的副本。u64 实现了 Copy。
    pub fn as_millis(&self) -> u64 {
        self.0
    }
}

/// 分别报告数字缺失、单位无法识别和换算越界。错误可独立于输入字符串保存。
#[derive(Debug, PartialEq, Eq)]
pub enum ParseSpanError {
    MissingNumber,
    UnknownUnit(String),
    Overflow,
}

// FromStr 来自标准库，Span 定义在当前 crate，因此可以在这里实现这个 trait。
impl FromStr for Span {
    // Err 是 FromStr 要求指定的关联类型。这份实现把它确定为 ParseSpanError。
    type Err = ParseSpanError;

    /// 只接受 ASCII 数字，后面紧跟 ms、s 或 m。成功后不再借用输入。
    ///
    /// ```
    /// let span = "90s".parse::<spanfmt::Span>().unwrap();
    /// assert_eq!(span.as_millis(), 90_000);
    /// assert_eq!(span.to_string(), "1m 30s");
    /// ```
    fn from_str(input: &str) -> Result<Self, Self::Err> {
        // find 接受判断单个 char 的闭包，返回首个非数字的字节偏移。
        // 全是数字时从末尾切开，得到空单位。两种位置都是合法的 UTF-8 边界。
        let split = input
            .find(|c: char| !c.is_ascii_digit())
            .unwrap_or(input.len());
        // unwrap_or 在 Some 时取出位置，None 时取默认值。split_at 借出前后两段 &str。
        let (digits, unit) = input.split_at(split);
        if digits.is_empty() {
            return Err(ParseSpanError::MissingNumber);
        }

        // 每个分支交出换算因子。其余后缀连同原样文本一起放进错误变体。
        let factor = match unit {
            "ms" => 1,
            "s" => SECOND,
            "m" => MINUTE,
            other => return Err(ParseSpanError::UnknownUnit(other.to_owned())),
        };

        // 已知是非空十进制数字串，解析失败只可能是数值太大。
        // map_err 只转换 Err，|_| 不绑定原来的 ParseIntError。? 在失败时从 from_str 提前返回。
        let n = digits
            .parse::<u64>()
            .map_err(|_| ParseSpanError::Overflow)?;
        // 数字本身装得下，乘完也可能越界。ok_or 把 None 转成指定错误。
        let millis = n.checked_mul(factor).ok_or(ParseSpanError::Overflow)?;
        Ok(Self(millis))
    }
}

impl Display for Span {
    /// 按从大到小的顺序输出非零部分。零单独写为 0ms。
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        // &mut 让当前调用独占借用格式化器，'_ 留给编译器推断格式化器内部的生命周期。
        let ms = self.as_millis();
        // 数组中的元素都是 (u64, &str)。每轮 for 直接解构出数值和单位。
        let parts = [
            (ms / MINUTE, "m"),
            (ms % MINUTE / SECOND, "s"),
            (ms % SECOND, "ms"),
        ];
        let mut separator = "";
        for (value, unit) in parts {
            if value != 0 {
                // write! 直接写入调用者提供的格式化器。成功写过一项才需要分隔符。
                write!(f, "{separator}{value}{unit}")?;
                separator = " ";
            }
        }
        if ms == 0 {
            f.write_str("0ms")?;
        }
        Ok(())
    }
}

impl Display for ParseSpanError {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        // self 是 &ParseSpanError。匹配时借出内部 String，unit 的类型是 &String。
        match self {
            Self::MissingNumber => f.write_str("开头需要非负十进制整数"),
            Self::UnknownUnit(unit) => write!(f, "未知单位 {unit:?}，仅支持 ms、s、m"),
            Self::Overflow => f.write_str("时长超出 u64 毫秒范围"),
        }
    }
}

// Error 要求实现 Debug 和 Display。这里没有额外的底层错误需要转交。
impl std::error::Error for ParseSpanError {}
