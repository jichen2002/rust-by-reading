//! 只在测试时编译的手写展开对照。这里没有 derive，保留和 jobs::Job 相同的字段。
//! 为便于阅读，Option、Result 等使用导言模块中的短名，宏输出使用绝对路径。

use std::fmt::Display;

pub struct Job<'a, T>
where
    T: Display,
{
    pub label: &'a str,
    pub body: T,
    pub urgent: bool,
}

// 第一段生成物。None 表示还未设置，所以即使字段有默认值也暂存为 Option。
pub struct JobBuilder<'a, T>
where
    T: Display,
{
    label: Option<&'a str>,
    body: Option<T>,
    urgent: Option<bool>,
}

// 第二段生成物。给原类型添加进入构建流程的关联函数。
impl<'a, T> Job<'a, T>
where
    T: Display,
{
    pub fn builder() -> JobBuilder<'a, T> {
        JobBuilder {
            label: None,
            body: None,
            urgent: None,
        }
    }
}

// 第三段生成物。每次移交整个构建器，字段 T 无需提供 Clone。
impl<'a, T> JobBuilder<'a, T>
where
    T: Display,
{
    pub fn label(mut self, value: &'a str) -> Self {
        self.label = Some(value);
        self
    }

    pub fn body(mut self, value: T) -> Self {
        self.body = Some(value);
        self
    }

    pub fn urgent(mut self, value: bool) -> Self {
        self.urgent = Some(value);
        self
    }

    pub fn build(self) -> Result<Job<'a, T>, &'static str>
    where
        bool: Default,
    {
        Ok(Job {
            label: self.label.ok_or("缺少字段 label")?,
            body: self.body.ok_or("缺少字段 body")?,
            urgent: self.urgent.unwrap_or_default(),
        })
    }
}

#[test]
fn handwritten_and_derived_agree() {
    // as 只给导入的类型起本地别名。这里的 Job 指手写版，Derived 指 jobs 模块的派生版。
    use crate::jobs::Job as Derived;

    let hand = Job::builder()
        .label("日报")
        .body(1)
        .body(2)
        .build()
        .unwrap();
    let actual = Derived::builder()
        .label("日报")
        .body(1)
        .body(2)
        .build()
        .unwrap();
    assert_eq!(
        (hand.label, hand.body, hand.urgent),
        (actual.label, actual.body, actual.urgent)
    );
    assert_eq!((actual.body, actual.urgent), (2, false));

    // 这条链没有调用 body，无法根据实参推断 T。用 ::<i32> 明确正文类型。
    let hand = Job::<i32>::builder().urgent(true).label("支付").build();
    let actual = Derived::<i32>::builder().urgent(true).label("支付").build();
    assert_eq!(hand.err(), actual.err());
}
