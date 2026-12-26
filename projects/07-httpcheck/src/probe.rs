//! 从一次 GET 开始读。`status` 关心响应头，`probe` 再把状态码、超时和网络错误分类。

use std::fmt;
use std::time::{Duration, Instant};

use reqwest::{Client, StatusCode, Url};

use crate::config::Service;

/// 一次请求的结果。即使状态码为 503，也说明收到了 HTTP 响应。
#[derive(Debug)]
pub enum Outcome {
    /// 已收到响应头，保留实际状态码。
    Http(StatusCode),
    /// 等待请求完成时超时。
    Timeout,
    /// 未取得可用的 HTTP 响应，保留去掉 URL 的请求错误供调用者检查。
    Network(reqwest::Error),
}

/// 一项检查的最终记录。耗时从任务开始检查算起，排队时间不在内。
#[derive(Debug)]
pub struct Report {
    pub name: String,
    pub outcome: Outcome,
    pub elapsed: Duration,
}

impl Report {
    /// 仅 HTTP 2xx 算作健康。借用记录，调用者之后仍可打印它。
    pub fn healthy(&self) -> bool {
        // matches! 只回答是否匹配。借用枚举时 code 是 &StatusCode，if 守卫再判断是否属于 2xx。
        matches!(&self.outcome, Outcome::Http(code) if code.is_success())
    }
}

/// 只取响应头中的状态码。借用客户端，消耗本次请求的 URL。
/// send 失败就把原始错误交还给上层，4xx 或 5xx 仍保留为 Ok 中的值。
async fn status(client: &Client, url: Url) -> reqwest::Result<StatusCode> {
    // send() 构造 Future，.await 等到 Result，? 再解出 Response 或提前返回 Err。
    let response = client.get(url).send().await?;
    Ok(response.status())
}

/// 把请求失败也变成一行结果，这样其他服务能继续检查。
pub(crate) async fn probe(client: &Client, service: Service) -> Report {
    // Instant 记录单调时钟上的时刻，elapsed() 返回 Duration，包含在网络等待中挂起的时间。
    let start = Instant::now();
    // 等待时需要保留 start 和 service.name。移走 url 后仍可用未移动的字段。
    let outcome = match status(client, service.url).await {
        Ok(code) => Outcome::Http(code),
        Err(error) if error.is_timeout() => Outcome::Timeout,
        // without_url 取走错误并返回去掉 URL 的版本，避免把查询参数带进后续诊断。
        Err(error) => Outcome::Network(error.without_url()),
    };
    Report {
        name: service.name,
        outcome,
        elapsed: start.elapsed(),
    }
}

/// 输出三列，用制表符分隔。保留整数毫秒，换行由调用方写入。
impl fmt::Display for Report {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}\t", self.name)?;
        match &self.outcome {
            Outcome::Http(code) => {
                let label = if self.healthy() { "OK" } else { "HTTP" };
                write!(f, "{label} {}", code.as_u16())?;
            }
            Outcome::Timeout => write!(f, "TIMEOUT")?,
            Outcome::Network(error) if error.is_connect() => write!(f, "NETWORK connect")?,
            Outcome::Network(_) => write!(f, "NETWORK transport")?,
        }
        write!(f, "\t{} ms", self.elapsed.as_millis())
    }
}
