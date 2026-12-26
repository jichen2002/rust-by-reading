//! HTTP 层做输入校验和响应转换。Handler 只知道如何投递命令，不接触日志文件。
//! 对照 `put` 的参数解构和 `dispatch` 中的两次等待，观察数据在哪里换了所有者。

use crate::store::{Change, Command, MAX_VALUE, Message, Reply, valid_key};
use axum::{
    Router,
    extract::{DefaultBodyLimit, Path, State},
    http::StatusCode,
    response::{IntoResponse, Response},
    routing::get,
};
use tokio::sync::{mpsc, oneshot};

/// Clone 只复制发送句柄。所有请求仍把消息送往同一条队列。
#[derive(Clone)]
struct App {
    sender: mpsc::Sender<Message>,
}

pub(crate) fn router(sender: mpsc::Sender<Message>) -> Router {
    // 同一路径按 HTTP 方法选择处理函数。层 DefaultBodyLimit 限制本例 String 提取器读取的字节数。
    // with_state 交出共享状态，Axum 为需要 State<App> 的请求克隆发送句柄。
    Router::new()
        .route("/kv/{key}", get(read).put(put).delete(delete))
        .layer(DefaultBodyLimit::max(MAX_VALUE))
        .with_state(App { sender })
}

/// 左边是模式，右边是类型。State 取共享状态，Path 取解码后的键。
/// String 消费请求体，按 Axum 的提取顺序必须放在最后。非法 UTF-8 会提前返回 400。
async fn put(State(app): State<App>, Path(key): Path<String>, value: String) -> impl IntoResponse {
    // 闭包按值取得 value，只有键合法时才会构造写命令。
    dispatch(app, key, |key| Command::Write(Change::Put { key, value })).await
}

async fn read(State(app): State<App>, Path(key): Path<String>) -> impl IntoResponse {
    // 枚举的元组变体也能当成构造函数传递，签名为 String -> Command。
    dispatch(app, key, Command::Get).await
}

async fn delete(State(app): State<App>, Path(key): Path<String>) -> impl IntoResponse {
    dispatch(app, key, |key| Command::Write(Change::Delete { key })).await
}

/// FnOnce 允许构造函数在一次调用中取走捕获的值。各分支统一返回具体的 Response。
async fn dispatch(app: App, key: String, build: impl FnOnce(String) -> Command) -> Response {
    if !valid_key(&key) {
        return (StatusCode::BAD_REQUEST, "无效的键").into_response();
    }

    let (reply, response) = oneshot::channel();
    let message = Message {
        command: build(key),
        reply,
    };
    // 第一次等待只保证入队。发送失败说明接收端已关闭，命令没有交出去。
    if app.sender.send(message).await.is_err() {
        return (StatusCode::SERVICE_UNAVAILABLE, "存储已关闭").into_response();
    }

    // 第二次等待才是命令的执行结果。回信通道断开，不能把写操作宣告为成功或未生效。
    match response.await {
        Ok(Reply::Value(value)) => value.into_response(),
        Ok(Reply::Done) => StatusCode::NO_CONTENT.into_response(),
        Ok(Reply::Missing) => StatusCode::NOT_FOUND.into_response(),
        Err(_) => (StatusCode::SERVICE_UNAVAILABLE, "未收到存储确认，结果未知").into_response(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::to_bytes;

    #[tokio::test]
    async fn distinguish_closed_queue_and_lost_acknowledgment() {
        let (sender, mut queue) = mpsc::channel(1);
        let app = App { sender };
        let key = "poem".to_owned();
        // 直接构造两个提取器的结果，跳过路由与网络。调用 async fn 此刻只创建 Future。
        let request = put(State(app.clone()), Path(key.clone()), "first".into());
        let lose_reply = async move {
            // 先成功收到消息，再丢弃回信地址和队列。与存储线程异常退出效果相同。
            drop(queue.recv().await.unwrap());
        };
        // join! 在同一任务内轮询两条分支，按参数顺序返回元组。第二项 () 对应丢弃消息的分支。
        let (first, ()) = tokio::join!(request, lose_reply);
        let second = put(State(app), Path(key), "second".into()).await;
        for (response, reason) in [
            (first.into_response(), "未收到存储确认，结果未知"),
            (second.into_response(), "存储已关闭"),
        ] {
            assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE);
            // into_body 消耗响应。Axum 的 to_bytes 在 1024 字节上限内收齐正文，区分相同状态码的原因。
            assert_eq!(to_bytes(response.into_body(), 1024).await.unwrap(), reason);
        }
    }
}
