//! 给带命名字段的结构体生成按值构建器。先看入口 Builder，再看 expand 生成的三段代码。
//! 使用者的原始结构体由编译器保留，这里的输出只追加新定义。

use proc_macro::TokenStream;
use quote::{format_ident, quote};
use syn::{Data, DeriveInput, Error, Field, Fields, parse_macro_input, parse_quote};

/// 派生 `类型名Builder` 和同名字段的设置方法。`#[builder(default)]` 允许缺省。
///
/// 不支持元组结构体，错误在宏调用方的编译阶段报告。
///
/// ```compile_fail
/// use builder_macro::Builder;
/// #[derive(Builder)]
/// struct Pair(u32, u32);
/// ```
///
/// 字段上的未知选项同样被拒绝。
///
/// ```compile_fail
/// use builder_macro::Builder;
/// #[derive(Builder)]
/// struct Bad { #[builder(optional)] x: u32 }
/// ```
#[proc_macro_derive(Builder, attributes(builder))]
pub fn derive_builder(input: TokenStream) -> TokenStream {
    // 解析失败时宏会提前返回编译诊断。展开阶段的错误也转换成 compile_error!。
    let input = parse_macro_input!(input as DeriveInput);
    expand(input)
        .unwrap_or_else(Error::into_compile_error)
        .into()
}

/// 只接受一个无参数的 default 标记。由 syn 保留出错属性的源码位置。
fn defaulted(field: &Field) -> syn::Result<bool> {
    let mut found = false;
    for attr in &field.attrs {
        if attr.path().is_ident("builder") {
            let option = attr.parse_args::<syn::Ident>()?;
            if found || option != "default" {
                return Err(Error::new_spanned(attr, "只允许一次 #[builder(default)]"));
            }
            found = true;
        }
    }
    Ok(found)
}

/// 去掉编译器入口类型后，普通单元测试也能直接用 syn 的语法树检查错误分支。
fn expand(input: DeriveInput) -> syn::Result<proc_macro2::TokenStream> {
    let name = &input.ident;
    let vis = &input.vis;
    let builder = format_ident!("{}Builder", name);
    let fields = match &input.data {
        Data::Struct(data) => match &data.fields {
            Fields::Named(fields) => &fields.named,
            _ => return Err(Error::new_spanned(name, "需要具名字段")),
        },
        _ => return Err(Error::new_spanned(name, "Builder 仅支持结构体")),
    };
    // 属性的注册范围覆盖整个输入。结构体上的标记没有定义语义，明确提示放错位置。
    for attr in &input.attrs {
        if attr.path().is_ident("builder") {
            return Err(Error::new_spanned(attr, "请把 builder 标记放在字段上"));
        }
    }

    let mut names = Vec::new();
    let mut types = Vec::new();
    let mut initializers = Vec::new();
    // 只在 build 上追加默认值需要的类型约束，不强求每个泛型参数都实现 Default。
    let mut defaults = Vec::new();
    for field in fields {
        // Fields::Named 保证每个字段有名字，语法树以 Option 兼容其他种类的字段。
        let id = field.ident.as_ref().expect("具名字段必有名称");
        if id == "build" || id == "r#build" {
            return Err(Error::new_spanned(id, "build 是构建器的保留方法名"));
        }
        let ty = &field.ty;
        names.push(id);
        types.push(ty);
        // quote! 中 #id 插入标识符，生成的 self 指构建器实例。
        if defaulted(field)? {
            defaults.push(ty);
            initializers.push(quote! { self.#id.unwrap_or_default() });
        } else {
            initializers.push(quote! {
                self.#id.ok_or(::core::concat!("缺少字段 ", ::core::stringify!(#id)))?
            });
        }
    }

    // 声明、impl 和类型实参位置的写法不同。保留用户的 where 子句和泛型默认值。
    let generics = &input.generics;
    let (impl_params, args, predicates) = generics.split_for_impl();
    let mut method = syn::Generics::default();
    for ty in defaults {
        method
            .make_where_clause()
            .predicates
            .push(parse_quote!(#ty: ::core::default::Default));
    }
    let method_bounds = &method.where_clause;
    // #( ... )* 依次取出同下标的字段名、字段类型或初始化表达式，重复生成代码。
    Ok(quote! {
        #vis struct #builder #generics #predicates {
            #(#names: ::core::option::Option<#types>,)*
        }

        impl #impl_params #name #args #predicates {
            #vis fn builder() -> #builder #args {
                #builder { #(#names: ::core::option::Option::None,)* }
            }
        }

        impl #impl_params #builder #args #predicates {
            #(
                #vis fn #names(mut self, value: #types) -> Self {
                    self.#names = ::core::option::Option::Some(value);
                    self
                }
            )*

            #vis fn build(self) -> ::core::result::Result<#name #args, &'static str>
                #method_bounds
            {
                ::core::result::Result::Ok(#name { #(#names: #initializers,)* })
            }
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn malformed_shapes_and_options_are_diagnostics() {
        // 这里实际执行派生宏的展开函数，因此可以检查具体诊断内容。
        for (source, reason) in [
            ("enum E { A }", "仅支持结构体"),
            ("struct X(String);", "具名字段"),
            ("struct X { build: bool }", "保留方法名"),
            ("struct X { #[builder(maybe)] x: bool }", "只允许一次"),
            (
                "struct X { #[builder(default)] #[builder(default)] x: bool }",
                "只允许一次",
            ),
            ("#[builder(default)] struct X { x: bool }", "放在字段上"),
        ] {
            let input = syn::parse_str(source).unwrap();
            assert!(expand(input).unwrap_err().to_string().contains(reason));
        }
    }
}
