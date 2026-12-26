//! 把多行 key=value 合成一行查询字符串。每行同时占用两个可复用的编码缓冲区。
//! 只把 ASCII 字母、数字及 -._~ 原样写出，其他字节用大写十六进制表示。

use object_pool::{Guard, Pool};

/// 返回的守卫只依赖池。输入文字编码完即可释放，守卫里的 String 拥有编码结果。
fn component<'p>(pool: &'p Pool<String>, input: &str) -> Result<Guard<'p, String>, &'static str> {
    // b"…" 是字节串字面量。这里固定有 16 个 ASCII 字节，可用一个十六进制数位作下标。
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    let mut buffer = pool.checkout().ok_or("没有空闲缓冲区")?;
    // bytes 逐个交出 UTF-8 字节 u8。matches! 用 | 连接备选模式，匹配任一字节就返回 true。
    for byte in input.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~') {
            // push 是 String 的方法。通过 DerefMut，编译器可以从可变守卫借到 &mut String。
            buffer.push(char::from(byte));
        } else {
            buffer.push('%');
            // 一个字节拆成高、低两个四位数，各自范围都是 0..=15。
            // usize::from 把 u8 无损扩宽成索引。查表得到 ASCII 字节，再转成 push 需要的 char。
            buffer.push(char::from(HEX[usize::from(byte >> 4)]));
            buffer.push(char::from(HEX[usize::from(byte & 15)]));
        }
    }
    Ok(buffer)
}

/// 两个部分都准备好后才修改输出。第二次申请失败时，? 会触发第一个守卫析构。
fn append_pair(pool: &Pool<String>, line: &str, output: &mut String) -> Result<(), &'static str> {
    let (key, value) = line.split_once('=').ok_or("缺少等号")?;
    if key.is_empty() {
        return Err("键不能为空");
    }
    // 同名绑定把输入的 &str 换成 Guard<'_, String>。两个守卫各自拥有编码后的字符串。
    let key = component(pool, key)?;
    let value = component(pool, value)?;
    if !output.is_empty() {
        output.push('&');
    }
    // &Guard<String> 经过 &String 继续解引用强制转换成 &str。输出只复制编码后的字节。
    output.push_str(&key);
    output.push('=');
    output.push_str(&value);
    Ok(())
    // value、key 依次归还。下一行可复用两个已经分配过空间的 String。
}

/// 一行一对键值。保留顺序和重复键，空文件不产生输出。
pub fn encode(input: &str) -> Result<String, String> {
    // 传给池的是 String::clear 这个方法本身。守卫在归还时才会传入具体的 &mut String。
    let pool = Pool::new(vec![String::new(), String::new()], String::clear);
    let mut output = String::new();
    for (index, line) in input.lines().enumerate() {
        append_pair(&pool, line, &mut output).map_err(|e| format!("第 {} 行，{e}", index + 1))?;
    }
    if !output.is_empty() {
        output.push('\n');
    }
    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn early_return_releases_first_buffer_without_partial_output() {
        let pool = Pool::new(vec![String::new()], String::clear);
        // 预先写入一对参数，用来发现编码失败后是否多出了 & 或半个键。
        let mut output = String::from("old=1");
        assert_eq!(
            append_pair(&pool, "key=value", &mut output),
            Err("没有空闲缓冲区")
        );
        assert_eq!(output, "old=1");
        // 空闲数证明已归还，再次取出检查 is_empty 才能证明内容也已清空。
        assert_eq!(pool.available(), 1);
        assert!(pool.checkout().unwrap().is_empty());
    }

    #[test]
    fn encodes_bytes_instead_of_unicode_scalar_values() {
        assert_eq!(
            // lines 去掉 CRLF，split_once 只切第一个等号。末行的第二个等号属于值。
            encode("a=\r\na=中🙂\r\n-._~=a=b+c").unwrap(),
            "a=&a=%E4%B8%AD%F0%9F%99%82&-._~=a%3Db%2Bc\n"
        );
        assert_eq!(encode("").unwrap(), "");
        assert!(encode("=bad").is_err());
        assert!(encode("\n").is_err());
    }
}
