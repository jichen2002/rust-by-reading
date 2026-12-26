//! 记录的类型和纯查询逻辑。这里只接触已经验证过的数据，没有文件 IO。

use serde::{Deserialize, Serialize};

/// 一条记录拥有两个字符串。即使读取下一行时释放了原始文本，它仍独立有效。
/// serde 的两个派生宏分别生成反序列化和序列化实现。Debug 方便测试显示失败值。
#[derive(Debug, Deserialize, Serialize)]
pub(super) struct Record {
    id: String,
    route: String,
    elapsed_ms: u64,
}

/// 返回指定路由最慢的请求，并列取最后一条。空切片或无匹配时返回 None。
/// 'a 把结果与日志切片关联，查询词只在函数内部借用。
pub(super) fn slowest<'a>(rows: &'a [Record], route: &str) -> Option<&'a Record> {
    rows.iter()
        // iter 产生 &Record。filter 再借用每个候选项，row 因而是 &&Record。
        // 字段访问自动解引用，as_str 借出路由。右侧的 route 来自闭包外部。
        .filter(|row| row.route.as_str() == route)
        // max_by_key 驱动整个遍历。闭包给出 u64 比较键，保留的仍是 &Record。
        .max_by_key(|row| row.elapsed_ms)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn route_can_expire_before_the_borrowed_record() {
        let rows = [Record {
            id: "first".into(),
            route: "/login".into(),
            elapsed_ms: 0,
        }];
        let hit = {
            let temporary = String::from("/login");
            slowest(&rows, &temporary).unwrap()
        };
        // 查询词已释放。指针相等还能保证结果来自原切片的同一个位置。
        assert!(std::ptr::eq(hit, &rows[0]));
        assert!(slowest(&rows, "/log").is_none());
        assert!(slowest(&[], "/login").is_none());
    }
}
