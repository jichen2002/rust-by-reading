//! 在 UTF-8 文本中查找包含指定子串的行。区分大小写，按原顺序返回完整行切片。
//! 空查询匹配每一行。行的边界由 str::lines 决定，行尾的 LF 或 CRLF 不在结果中。
//!
//! 按 find_loop → find_iter → find_lazy 的顺序读。注意前两份结果完成了搜索，
//! 最后一份结果还要继续搜索。这决定了返回值是否需要保留查询词的借用。

/// 命令式写法。立即收集匹配行，没有匹配时返回空向量。
///
/// `'text` 把结果中的切片与原文联系起来。只要还要使用结果，原文就必须有效。
/// 下面两段只改变最后一次读取 hits 的位置。drop 按值接收 text，立即释放原文。
///
/// ```
/// let text = String::from("ERROR 登录超时");
/// let hits = minigrep::find_loop(&text, "ERROR");
/// assert_eq!(hits.len(), 1); // 最后一次使用 hits。
/// drop(text); // hits 这个名字仍在作用域内，但后面不再使用它。
/// ```
///
/// ```compile_fail,E0505
/// let text = String::from("ERROR 登录超时");
/// let hits = minigrep::find_loop(&text, "ERROR");
/// drop(text); // E0505，下一行仍需要这次借用，不能移走 text。
/// assert_eq!(hits.len(), 1);
/// ```
///
/// 同样，也不能把结果带出原文所在的块后再用。
///
/// ```compile_fail,E0597
/// let hits = {
///     let text = String::from("ERROR 登录超时");
///     minigrep::find_loop(&text, "ERROR")
/// };
/// assert_eq!(hits.len(), 1); // text 已离开作用域，hits 里的引用不能再使用。
/// ```
pub fn find_loop<'text>(text: &'text str, query: &str) -> Vec<&'text str> {
    // 'text 给原文的借用起名。返回的 Vec 拥有存放引用的空间，每个 &str 仍借用原文。
    // mut 允许 push 改变向量。元素类型由 push 的参数和函数返回类型共同确定。
    let mut hits = Vec::new();
    for line in text.lines() {
        // line 是指向原文的 &str。contains 只回答是否出现过，同一行只推入一次。
        if line.contains(query) {
            hits.push(line);
        }
    }
    // 转移向量的所有权。向量里保存的是切片引用，不需要复制各行的字符。
    hits
}

/// 函数式写法。和 `find_loop` 返回同一种向量，查询词可以在返回后释放。
///
/// ```
/// let text = String::from("INFO ready\nERROR 登录超时");
/// let hits = {
///     let query = String::from("ERROR");
///     minigrep::find_iter(&text, &query)
/// };
/// assert_eq!(hits, ["ERROR 登录超时"]);
/// ```
pub fn find_iter<'text>(text: &'text str, query: &str) -> Vec<&'text str> {
    text.lines()
        // 两条竖线之间是参数。filter 借用候选项做判断，所以 line 是 &&str。
        // query 来自外层，闭包借用它。访问 str 的方法时会自动解引用。
        .filter(|line| line.contains(query))
        // collect 在返回前驱动遍历，目标容器 Vec<&str> 由返回类型推断。
        .collect()
}

/// 惰性写法。每次调用 `next` 时才向前寻找下一条匹配，不预先收集所有结果。
///
/// 取出的一行只借用原文，可以比查询词活得更久。
///
/// ```
/// let text = String::from("INFO ready\nERROR 登录超时");
/// let first = {
///     let query = String::from("ERROR");
///     minigrep::find_lazy(&text, &query).next()
/// };
/// assert_eq!(first, Some("ERROR 登录超时"));
/// ```
///
/// 若把同一次 `next` 放到代码块外面，查询词就活得不够久。
///
/// ```compile_fail,E0597
/// let text = String::from("INFO ready\nERROR 登录超时");
/// let mut hits = {
///     let query = String::from("ERROR");
///     minigrep::find_lazy(&text, &query)
/// };
/// assert_eq!(hits.next(), Some("ERROR 登录超时"));
/// ```
pub fn find_lazy<'text, 'query>(
    text: &'text str,
    query: &'query str,
) -> impl Iterator<Item = &'text str> + use<'text, 'query> {
    // Item 只标 'text。use<...> 列出迭代器内部可使用的两个生命周期。
    // move 把 query 这个 &str 按值放进闭包，复制的是引用，原字符串仍归调用者。
    text.lines().filter(move |line| line.contains(query))
}
