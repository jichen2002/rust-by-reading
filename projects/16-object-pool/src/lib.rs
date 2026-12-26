//! 单线程、固定容量、无需等待的对象池。调用者取得一个 Guard，退出作用域时归还对象。
//! 先看 Pool::checkout，再看 Guard 如何提供访问和自动归还。

use std::cell::RefCell;
use std::ops::{Deref, DerefMut};

/// 保存闲置对象的栈。初始化时交入全部对象和一个不会 panic 的重置函数。
pub struct Pool<T> {
    free: RefCell<Vec<T>>,
    // 小写 fn 是函数指针类型。签名匹配的函数项或不捕获环境的普通闭包都能转成它。
    // 每次归还时传入 &mut T，省略的返回类型是 ()。
    reset: fn(&mut T),
}

impl<T> Pool<T> {
    /// 移入空闲列表，初始容量就是对象个数。允许空池，不自动扩容。
    pub fn new(items: Vec<T>, reset: fn(&mut T)) -> Self {
        Self {
            free: RefCell::new(items),
            reset,
        }
    }

    /// 此刻可取出的对象个数。统计不含租出的对象。
    pub fn available(&self) -> usize {
        // borrow 返回 Ref<Vec<T>>。只在取长度时持有共享借用，返回的 usize 独立于它。
        self.free.borrow().len()
    }

    /// 取走最后一个空闲对象。池空时立即返回 None，已有的守卫仍可继续使用。
    ///
    /// 守卫只能在池仍存活时使用。下例试图先销毁池，编译器会拒绝。
    ///
    /// ```compile_fail,E0505
    /// use object_pool::Pool;
    /// let pool = Pool::new(vec![String::new()], String::clear);
    /// let guard = pool.checkout().unwrap();
    /// drop(pool);
    /// drop(guard);
    /// ```
    pub fn checkout(&self) -> Option<Guard<'_, T>> {
        // 闲置列表的独占借用只持续到分号。守卫拥有 T，自身不持有 RefMut<Vec<T>>。
        let value = self.free.borrow_mut().pop()?;
        Some(Guard {
            pool: self,
            value: Some(value),
        })
    }
}

/// 独占一个对象，并借用归还它的池。调用者可以借用或替换 T，不能直接取走私有的 Option。
/// 正常离开作用域会归还。刻意使用 mem::forget 跳过析构会永久损失这一个槽位。
///
/// 换入一个新值后，归还的也是新值。这里用空操作作为重置函数，方便观察。
///
/// ```
/// use object_pool::Pool;
/// let pool = Pool::new(vec![String::from("原件")], |_| {});
/// let mut guard = pool.checkout().unwrap();
/// let old = std::mem::replace(&mut *guard, String::from("替换件"));
/// assert_eq!(old, "原件");
/// drop(guard);
/// assert_eq!(pool.checkout().unwrap().as_str(), "替换件");
/// ```
pub struct Guard<'pool, T> {
    pool: &'pool Pool<T>,
    value: Option<T>,
}

impl<T> Deref for Guard<'_, T> {
    // Target 是解引用得到的目标类型。返回引用的有效期跟随本次对守卫的借用。
    type Target = T;

    fn deref(&self) -> &T {
        self.value.as_ref().expect("存活的守卫持有对象")
    }
}

impl<T> DerefMut for Guard<'_, T> {
    // 独占借用守卫后才能修改对象。同一个守卫不会交出两份同时可用的 &mut T。
    fn deref_mut(&mut self) -> &mut T {
        self.value.as_mut().expect("存活的守卫持有对象")
    }
}

impl<T> Drop for Guard<'_, T> {
    fn drop(&mut self) {
        // drop 只有 &mut self。take 用 None 填补空位，允许把原对象按值取出来。
        if let Some(mut value) = self.value.take() {
            // 括号区分调用函数指针字段和调用同名方法。先重置，再让其他人拿到它。
            (self.pool.reset)(&mut value);
            self.pool.free.borrow_mut().push(value);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_outstanding_guards_can_mutate_independently() {
        // value 是参数，0 是字面量，闭包不捕获外部变量，能转换成 fn(&mut i32)。
        let pool = Pool::new(vec![0, 0], |value| *value = 0);
        let mut first = pool.checkout().unwrap();
        let mut second = pool.checkout().unwrap();
        *first += 1;
        *second += 2;
        assert_eq!((*first, *second), (1, 2));
        assert!(pool.checkout().is_none());
        drop(first);
        assert_eq!(pool.available(), 1);
        assert_eq!(*pool.checkout().unwrap(), 0);
        assert_eq!(*second, 2);
    }

    #[test]
    fn string_is_empty_but_retains_allocated_capacity() {
        let pool = Pool::new(vec![String::new()], String::clear);
        // 块的尾表达式只把容量数值交给外层。text 在块尾归还，下一次申请才能成功。
        let capacity = {
            let mut text = pool.checkout().unwrap();
            text.push_str("已分配的内容");
            text.capacity()
        };
        let reused = pool.checkout().unwrap();
        assert!(reused.is_empty());
        assert_eq!(reused.capacity(), capacity);
    }

    #[test]
    fn empty_pool_stays_empty() {
        let pool = Pool::new(Vec::<String>::new(), String::clear);
        assert!(pool.checkout().is_none());
        assert_eq!(pool.available(), 0);
    }
}
