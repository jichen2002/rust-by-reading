//! 从外向内依次检查路径前缀、扣减额度，最后把路径尾部借给调用方。
//! 从 `stack` 的包裹顺序开始，沿各层的 `Service::call` 走到 `Echo`。

use std::io::{self, BufRead, Write};

/// 同步服务。请求类型由泛型参数指定，响应和失败类型交给每个实现选择。
pub trait Service<Request> {
    type Response;
    type Error;
    // &mut self 允许某一层跨请求保存状态，例如本次运行剩余的额度。
    fn call(&mut self, request: Request) -> Result<Self::Response, Self::Error>;
}

/// 描述怎样包装已有服务。创建包装只做一次，每条请求都会经过生成的服务。
pub trait Layer<S> {
    // 左侧 Service 是 Layer 的关联类型名。Self::Service 读作“这层造出来的具体类型”。
    type Service;
    fn layer(&self, inner: S) -> Self::Service;
}

/// 单条请求的失败会写进报告，后续请求仍继续处理。
#[derive(Debug, PartialEq)]
pub enum Rejection {
    Outside,
    Exhausted,
}

/// 叶子服务直接返回收到的切片。实际被调用时，前缀已经在外层剥离。
pub struct Echo;

impl<'a> Service<&'a str> for Echo {
    type Response = &'a str;
    type Error = Rejection;

    fn call(&mut self, request: &'a str) -> Result<Self::Response, Self::Error> {
        Ok(request)
    }
}

/// 只有以 /api/ 开头且有尾部的路径可以通过。
pub struct PrefixLayer;

/// 元组结构体按值保存内层服务。第一个字段没有 pub，外部通过 layer 组装。
pub struct Prefix<S>(S);

impl<S> Layer<S> for PrefixLayer {
    type Service = Prefix<S>;

    fn layer(&self, inner: S) -> Self::Service {
        Prefix(inner)
    }
}

impl<'a, S> Service<&'a str> for Prefix<S>
where
    S: Service<&'a str, Error = Rejection>,
{
    // 内层响应原样传递。若内层返回数字，这层的响应类型也会是数字。
    type Response = S::Response;
    type Error = Rejection;

    fn call(&mut self, request: &'a str) -> Result<Self::Response, Self::Error> {
        // strip_prefix 借出 Option<&str>。Option::filter 暂借其中的值，
        // 因此闭包拿到 &&str。缺前缀和空尾部都变为 None，再由 ok_or 转为 Err。
        let tail = request
            .strip_prefix("/api/")
            .filter(|tail| !tail.is_empty())
            .ok_or(Rejection::Outside)?;
        self.0.call(tail)
    }
}

/// 构造时给每个新服务一份独立额度。
pub struct LimitLayer(pub usize);

pub struct Limit<S> {
    remaining: usize,
    inner: S,
}

impl<S> Layer<S> for LimitLayer {
    type Service = Limit<S>;

    fn layer(&self, inner: S) -> Self::Service {
        Limit {
            remaining: self.0,
            inner,
        }
    }
}

impl<R, S> Service<R> for Limit<S>
where
    S: Service<R, Error = Rejection>,
{
    type Response = S::Response;
    type Error = Rejection;

    fn call(&mut self, request: R) -> Result<Self::Response, Self::Error> {
        if self.remaining == 0 {
            return Err(Rejection::Exhausted);
        }
        // 额度统计转交次数。即使内层失败，本次转交仍然计费。
        self.remaining -= 1;
        self.inner.call(request)
    }
}

/// 每次调用都组装一个新服务，固定顺序为 Prefix、Limit、Echo。
///
/// 只改变包裹顺序。两条链初始额度都是 1，第一行的错误相同，第二行才能看出区别。
///
/// ```rust
/// use middleware::{Echo, Layer, LimitLayer, PrefixLayer, Rejection, Service};
///
/// let mut prefix_first = PrefixLayer.layer(LimitLayer(1).layer(Echo));
/// let mut limit_first = LimitLayer(1).layer(PrefixLayer.layer(Echo));
/// assert_eq!(prefix_first.call("/public"), Err(Rejection::Outside));
/// assert_eq!(limit_first.call("/public"), Err(Rejection::Outside));
/// assert_eq!(prefix_first.call("/api/a"), Ok("a"));
/// assert_eq!(limit_first.call("/api/a"), Err(Rejection::Exhausted));
/// ```
pub fn stack() -> Prefix<Limit<Echo>> {
    PrefixLayer.layer(LimitLayer(2).layer(Echo))
}

/// 每个输入行都来自独立的临时 String。for<'a> 让同一个对象接受每一轮的新借用。
// type 只是别名。dyn 隐去外层实现的具体类型，关联类型仍要逐一指定。
pub type Endpoint = dyn for<'a> Service<&'a str, Response = &'a str, Error = Rejection>;

/// 每行写一份结果。读写故障直接返回，已经写出的行保留。
/// ?Sized 也允许 S 是大小只能在运行时确定的 trait 对象。
pub fn replay<S>(service: &mut S, input: impl BufRead, mut output: impl Write) -> io::Result<()>
where
    S: ?Sized + for<'a> Service<&'a str, Response = &'a str, Error = Rejection>,
{
    // BufRead::lines 按值接收读取器。每项是 io::Result<String>，
    // 解码或读取出错时，line? 提前结束 replay，不会转成某行的业务拒绝。
    for line in input.lines() {
        let path = line?;
        // 返回的 tail 最多借用到这一轮，写完即可丢弃 path。
        match service.call(&path) {
            Ok(tail) => writeln!(output, "200 {tail}")?,
            Err(Rejection::Outside) => writeln!(output, "404")?,
            Err(Rejection::Exhausted) => writeln!(output, "429")?,
        }
    }
    // Write::flush 也可能失败。保留尾表达式，直接将它的 io::Result<()> 交给调用者。
    output.flush()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn borrowed_tail_can_outlive_service() {
        let path = String::from("/api/青山");
        // 临时服务在这条语句末尾就销毁了。tail 的生命周期跟随 path。
        let tail = stack().call(path.as_str()).unwrap();
        assert_eq!(tail, "青山");
        // as_ptr 只取起始地址。前缀恰占 5 个 ASCII 字节，5 是合法的 UTF-8 边界。
        assert_eq!(tail.as_ptr(), path[5..].as_ptr());
    }

    #[test]
    fn outer_layer_decides_if_a_miss_costs_quota() {
        let mut reversed = LimitLayer(1).layer(PrefixLayer.layer(Echo));
        assert_eq!(reversed.call("/api/"), Err(Rejection::Outside));
        assert_eq!(reversed.call("/api/a"), Err(Rejection::Exhausted));
        let mut regular = stack();
        assert_eq!(regular.call("/api/"), Err(Rejection::Outside));
        assert_eq!(regular.call("/api/a"), Ok("a"));
    }
}
