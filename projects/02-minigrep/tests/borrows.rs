//! 进程测试能看到相同的文本。这里直接调用库，进一步核对切片指向哪里、借用持续多久。

use minigrep::{find_iter, find_lazy, find_loop};

#[test]
fn equal_lines_still_point_to_their_own_positions_in_the_file() {
    let text = String::from("命中\n跳过\n命中");
    // 两次 lines() 各建一个迭代器。next 从前取，DoubleEndedIterator 的 next_back 从后取。
    // 测试样本已知非空，unwrap 取出 Some 里的 &str，遇到 None 就让测试失败。
    let first = text.lines().next().unwrap();
    let last = text.lines().next_back().unwrap();

    // 这两行内容相同，字节地址却不同。只比较字符串内容发现不了取错位置的错误。
    assert_eq!(first, last);
    // ptr::eq 比较切片指针的地址和长度。这里长度相等，指向的起点不同。
    assert!(!std::ptr::eq(first, last));
    // 方括号创建定长数组，三项必须同类型。前两项让 collect 推断出 Vec<&str>。
    for hits in [
        find_loop(&text, "命中"),
        find_iter(&text, "命中"),
        find_lazy(&text, "命中").collect(),
    ] {
        assert_eq!(hits.len(), 2);
        assert!(std::ptr::eq(hits[0], first));
        assert!(std::ptr::eq(hits[1], last));
    }
}

#[test]
fn results_can_outlive_the_query() {
    // 用实际持有数据的 String，让查询词确实在内部代码块末尾被释放。
    let text = String::from("INFO ready\nERROR one\nERROR two");
    let (by_loop, by_iter, first) = {
        let query = String::from("ERROR");
        (
            find_loop(&text, &query),
            find_iter(&text, &query),
            find_lazy(&text, &query).next(),
        )
    };

    // 这里已没有 query，两个向量和惰性版先前交出来的行仍然有效。
    assert_eq!(by_loop, ["ERROR one", "ERROR two"]);
    assert_eq!(by_iter, by_loop);
    assert_eq!(first, Some(by_loop[0]));
}

#[test]
fn next_resumes_after_the_previous_match() {
    let mut hits = find_lazy(include_str!("../fixtures/requests.txt"), "ERROR");
    // 每次 next 只交付一条匹配行，迭代器内部保留当前位置。
    let first = hits.next();
    assert_eq!(hits.next(), Some("ERROR storage full"));
    assert_eq!(hits.next(), None);
    assert_eq!(first, Some("ERROR 登录超时"));
}
