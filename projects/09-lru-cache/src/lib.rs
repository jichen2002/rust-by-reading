//! 小容量 LRU 缓存。哈希表持有值，双端队列从最久未用排到最近使用。
//! 按 new → put → get 的顺序读，观察三处接口向类型参数要求了哪些能力。

use std::borrow::Borrow;
use std::collections::{HashMap, VecDeque};
use std::hash::Hash;
use std::num::NonZeroUsize;

/// K 代表键，V 代表值。两个容器持有同一批键，每个键在队列中恰好出现一次。
/// 命中时要在线性时间内寻找队列位置，适合小缓存。
pub struct LruCache<K, V> {
    capacity: NonZeroUsize,
    values: HashMap<K, V>,
    order: VecDeque<K>,
}

impl<K, V> LruCache<K, V> {
    /// 建空表时无须比较或复制键。容量由调用方证明大于零，按实际用量增长。
    pub fn new(capacity: NonZeroUsize) -> Self {
        Self {
            capacity,
            values: HashMap::new(),
            order: VecDeque::new(),
        }
    }

    /// 按淘汰顺序查看键。这次只读遍历不会影响下一次淘汰。
    pub fn keys(&self) -> impl Iterator<Item = &K> {
        self.order.iter()
    }
}

// 这里的约束供下方的方法共同使用。V 不参加查找，无须实现 Hash、Eq 或 Clone。
impl<K: Hash + Eq, V> LruCache<K, V> {
    /// 命中时把键移到队尾，借出值。未命中则返回 None，原有顺序不变。
    /// Q 可以是 str。返回的引用借自缓存，与查询参数的寿命无关。
    ///
    /// ```
    /// use lru_cache::LruCache;
    /// let mut cache = LruCache::new(2.try_into().unwrap());
    /// cache.put("home".to_owned(), 42);
    /// let value = {
    ///     let name = String::from("home");
    ///     cache.get(name.as_str())
    /// };
    /// assert_eq!(value, Some(&42));
    /// ```
    pub fn get<Q>(&mut self, key: &Q) -> Option<&V>
    where
        K: Borrow<Q>,
        Q: Hash + Eq + ?Sized,
    {
        // ? 对 Option 也适用。查不到时直接返回 None，不扫描队列。
        let value = self.values.get(key)?;
        // 两个字段可以分别借用。value 仍指向表内，只有 order 需要修改。
        let index = self
            .order
            .iter()
            .position(|k| k.borrow() == key)
            .expect("表中的键也在队列中");
        let owned = self.order.remove(index).expect("刚刚找到了这个下标");
        self.order.push_back(owned);
        Some(value)
    }

    /// 插入或覆盖并标记为最近使用。只有添加新键且容量已满时才交回被淘汰的键值对。
    /// 两个容器各自持有键，所以只有这个方法额外要求 K: Clone。
    pub fn put(&mut self, key: K, value: V) -> Option<(K, V)>
    where
        K: Clone,
    {
        // 对相同类型的键，标准库提供 K: Borrow<K>。命中时 get 已更新顺序。
        if self.get(&key).is_some() {
            self.values.insert(key, value);
            return None;
        }
        let evicted = if self.values.len() == self.capacity.get() {
            // 非零容量且已满，队首一定有元素。remove 把值移出表，不需要克隆 V。
            let oldest = self.order.pop_front().expect("满缓存不为空");
            let old_value = self.values.remove(&oldest).expect("队首也在表中");
            Some((oldest, old_value))
        } else {
            None
        };
        self.order.push_back(key.clone());
        self.values.insert(key, value);
        evicted
    }
}
