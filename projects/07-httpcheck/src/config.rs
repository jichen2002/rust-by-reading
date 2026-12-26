//! 一次读完固定的服务列表，全部通过校验后才允许发出第一个请求。
//! 反序列化得到的是文件内容，调度器接收的是已检查、已转换的 `Config`。

use std::collections::HashSet;
use std::num::{NonZeroU32, NonZeroUsize};
use std::time::Duration;

use reqwest::Url;
use serde::Deserialize;

use crate::Error;

// derive 为两个结构体分别生成 Deserialize 实现。多写或拼错字段也报告错误。
// NonZeroUsize 把 0 排除在类型之外，避免并发上限为 0 时一项都不执行。
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FileConfig {
    concurrency: NonZeroUsize,
    timeout_ms: NonZeroU32,
    services: Vec<FileService>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FileService {
    name: String,
    url: String,
}

/// 一批检查使用同一个并发上限和单次请求超时。
/// `pub(crate)` 让本库的其他模块能读字段。同包的 main.rs 是另一个 crate，只能走公开接口。
#[derive(Debug)]
pub struct Config {
    pub(crate) concurrency: usize,
    pub(crate) timeout: Duration,
    pub(crate) services: Vec<Service>,
}

/// 单个任务直接拿走自己的名字和 URL，无须借用原始 JSON。
#[derive(Debug)]
pub(crate) struct Service {
    pub name: String,
    pub url: Url,
}

impl Config {
    /// 借用 JSON 文本，返回独立拥有数据的配置。这里只解析，不访问网络。
    ///
    /// 服务名必须唯一、非空且不含空白或控制字符。只允许本机回环地址的明文 HTTP。
    /// 文件格式错误、空列表、非法服务或零值参数都会拒绝整批配置。
    pub fn parse(text: &str) -> Result<Self, Error> {
        // 左侧的类型决定 from_str 应调用哪个 Deserialize 实现。成功只代表满足文件结构与字段类型。
        let file: FileConfig = serde_json::from_str(text)?;
        if file.services.is_empty() {
            return Err("services 至少需要一个服务".into());
        }

        // 标准库的 HashSet<String> 只用来判重，输出顺序由另一份 Vec<Service> 保留。
        let mut names = HashSet::new();
        let mut services = Vec::new();
        for entry in file.services {
            let name = entry.name;
            // chars() 逐个给出 Unicode 标量值。any 找到第一个满足条件的字符就停止。
            if name.is_empty() || name.chars().any(|c| c.is_whitespace() || c.is_control()) {
                return Err("服务名不能为空，也不能含空白或控制字符".into());
            }
            // insert 返回 false 表示已有同名项。集合留一份副本，原名稍后交给任务。
            if !names.insert(name.clone()) {
                return Err(format!("服务名重复：{name}").into());
            }

            let url = Url::parse(&entry.url)?;
            // 按解析后的主机字段匹配，防止把前缀相似的域名当成本机地址。
            // Some 内部的 | 表示两种字符串模式任选其一。
            if url.scheme() != "http"
                || !matches!(url.host_str(), Some("127.0.0.1" | "[::1]"))
                || !url.username().is_empty()
                || url.password().is_some()
                || url.fragment().is_some()
            {
                return Err(format!("{name} 只允许不含凭据和片段的本机 HTTP 地址").into());
            }
            services.push(Service { name, url });
        }

        Ok(Self {
            concurrency: file.concurrency.get(),
            // get 取出 u32。from_millis 需要 u64，这次无损扩宽由 From 提供。
            timeout: Duration::from_millis(u64::from(file.timeout_ms.get())),
            services,
        })
    }
}
