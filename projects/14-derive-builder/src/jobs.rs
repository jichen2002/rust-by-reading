//! 输入的一行生成一个任务。先看 Job 上的派生声明，再跟 parse 里的构建器调用。
//! 编译器生成的代码可以与 src/expanded.rs 中的手写版本对照。

// 此处导入的是派生宏。编译时它给 Job 添加 builder()，并生成 JobBuilder 及其方法。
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
    // split_once 只在第一个竖线处分开，返回 Option<(&str, &str)>。正文中可继续含有竖线。
    let (label, body) = line.split_once('|').ok_or("缺少分隔符 |")?;
    // 每个设置方法消耗旧的构建器并交还更新后的值，条件分支要把返回值接回来。
    let mut builder = Job::builder();
    // if let 在匹配到 Some 时绑定去掉前缀的切片。else 中的 label 仍是分割时的原值。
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
        // map_err 用行号和静态错误消息生成 String。? 失败时离开 render，已拼好的内容随之丢弃。
        let job = parse(line).map_err(|msg| format!("第 {} 行，{msg}", i + 1))?;
        let kind = if job.urgent { "紧急" } else { "普通" };
        // format! 创建临时 String，push_str 把借来的文本追加进 output。临时值用完即可释放。
        output.push_str(&format!("[{kind}] {} / {}\n", job.label, job.body));
    }
    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn required_fields_are_checked_in_declaration_order() {
        // err() 在失败时取出 Some(错误)，成功时得到 None。这里连两个字段都没填。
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
        // 只写 T，常量参数 N 取默认值 2。extra 缺省时使用 u32::default()。
        let batch = Batch::<u32>::builder().values([1, 2]).build().unwrap();
        assert_eq!(batch.values, [1, 2]);
        assert_eq!(batch.extra, 0);
        // 这次省略整组泛型实参。values 的形参是 [T; N]，[4] 让编译器推得 N = 1。
        let batch = Batch::builder().values([4]).extra(8).build().unwrap();
        assert_eq!(batch.extra, 8);
    }
}
