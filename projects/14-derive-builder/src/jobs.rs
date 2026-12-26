//! 输入的一行生成一个任务。先看 Job 上的派生声明，再跟 render 里的链式调用。
//! 编译器生成的代码可以与 src/expanded.rs 中的手写版本对照。

use builder_macro::Builder;
use std::fmt::Display;

/// 标签借用输入，正文可以是任何可显示的类型。urgent 缺省时取 bool 的默认值。
#[derive(Builder)]
pub struct Job<'a, T>
where
    T: Display,
{
    pub label: &'a str,
    pub body: T,
    #[builder(default)]
    pub urgent: bool,
}

/// 用前缀 ! 标注紧急任务。空字段跳过设置，以便 build 统一给出缺少的字段名。
pub fn parse(line: &str) -> Result<Job<'_, &str>, &'static str> {
    let (label, body) = line.split_once('|').ok_or("缺少分隔符 |")?;
    // 每个设置方法消耗旧的构建器并交还更新后的值，条件分支要把返回值接回来。
    let mut builder = Job::builder();
    let label = if let Some(label) = label.strip_prefix('!') {
        builder = builder.urgent(true);
        label
    } else {
        label
    };
    if !label.is_empty() {
        builder = builder.label(label);
    }
    if !body.is_empty() {
        builder = builder.body(body);
    }
    builder.build()
}

/// 收集完整报告。成功时标签和正文都借用原文，输出字符串独立拥有拼好的文本。
pub fn render(input: &str) -> Result<String, String> {
    let mut output = String::new();
    for (i, line) in input.lines().enumerate() {
        let job = parse(line).map_err(|msg| format!("第 {} 行，{msg}", i + 1))?;
        let kind = if job.urgent { "紧急" } else { "普通" };
        output.push_str(&format!("[{kind}] {} / {}\n", job.label, job.body));
    }
    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn required_fields_are_checked_in_declaration_order() {
        assert_eq!(parse("|").err(), Some("缺少字段 label"));
        assert_eq!(parse("demo|").err(), Some("缺少字段 body"));
        assert_eq!(parse("demo").err(), Some("缺少分隔符 |"));
    }

    #[test]
    fn supports_const_parameters_defaults_and_optional_fields() {
        #[derive(Builder)]
        struct Batch<T, const N: usize = 2> {
            values: [T; N],
            #[builder(default)]
            extra: T,
        }
        let batch = Batch::<u32>::builder().values([1, 2]).build().unwrap();
        assert_eq!(batch.values, [1, 2]);
        assert_eq!(batch.extra, 0);
        let batch = Batch::builder().values([4]).extra(8).build().unwrap();
        assert_eq!(batch.extra, 8);
    }
}
