//! 进程测试能看到相同的文本。这里直接调用库，进一步核对切片指向哪里、借用持续多久。

use minigrep::{find_iter, find_lazy, find_loop};

#[test]
fn equal_lines_still_point_to_their_own_positions_in_the_file() {
    let text = String::from("命中\n跳过\n命中");
    let first = text.lines().next().unwrap();
    let last = text.lines().next_back().unwrap();

    // 这两行内容相同，字节地址却不同。只比较字符串内容发现不了取错位置的错误。
    assert_eq!(first, last);
    assert!(!std::ptr::eq(first, last));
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
