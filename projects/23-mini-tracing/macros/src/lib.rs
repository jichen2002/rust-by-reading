//! 此 crate 在编译期运行，只产生代码。线程局部状态和 Future 包装都在主库实现。

use proc_macro::TokenStream;
use quote::quote;
use syn::{ItemFn, LitStr, parse_macro_input, parse_quote};

/// 函数式过程宏。只接受一个字符串字面量，校验后生成规范化的静态名称。
#[proc_macro]
pub fn span_name(input: TokenStream) -> TokenStream {
    // parse_macro_input! 在语法不匹配时直接生成编译错误，定位到原始输入。
    let text = parse_macro_input!(input as LitStr);
    // value() 解出字面量中的转义。trim 借出中间部分，to_ascii_lowercase 产生新的 String。
    let value = text.value().trim().to_ascii_lowercase();
    // all 在空序列上也为真，先单独拒绝空名。b'-' 是一个 u8，模式中的 | 表示二选一。
    if value.is_empty()
        || !value
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_'))
    {
        return syn::Error::new_spanned(
            text,
            "名称仅允许 ASCII 字母、数字、连字符和下划线，且不能为空",
        )
        .into_compile_error()
        .into();
    }
    // 生成的 token 是字符串字面量，运行时不需要再次分配和转换。
    quote!(#value).into()
}

/// 属性过程宏。保留原签名和其他属性，只改写安全 async fn 的函数体。
#[proc_macro_attribute]
pub fn instrument(args: TokenStream, item: TokenStream) -> TokenStream {
    // args 只含属性参数，item 是整项函数。syn 在签名中用 Option 记录关键字是否出现。
    let mut function = parse_macro_input!(item as ItemFn);
    if !args.is_empty() || function.sig.asyncness.is_none() || function.sig.unsafety.is_some() {
        return syn::Error::new_spanned(
            &function.sig,
            "instrument 只支持安全 async fn，且无需属性参数",
        )
        .into_compile_error()
        .into();
    }
    let name = &function.sig.ident;
    let body = &function.block;
    // #body 与 #name 是 quote 的插值语法。绝对路径避免要求调用点先 use Instrument。
    // 保留外层 async，等第一次轮询时才从当前环境读取父上下文。
    // 赋值目标是 Box<syn::Block>。parse_quote! 把模板解析为这个类型，替换语法树中的函数体。
    function.block = parse_quote!({
        ::mini_tracing::Instrument::instrument(
            async move #body,
            ::mini_tracing::Span::child(stringify!(#name))
        ).await
    });
    quote!(#function).into()
}
