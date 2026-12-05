//! A map that iterates in insertion order. The hash index inside it is never iterated.

use std::borrow::Borrow;
use std::collections::HashMap;
use std::hash::Hash;

#[derive(Clone)]
pub struct OrderedMap<K, V> {
    entries: Vec<(K, V)>,
    index: HashMap<K, usize>,
}

impl<K, V> Default for OrderedMap<K, V> {
    fn default() -> Self {
        OrderedMap {
            entries: Vec::new(),
            index: HashMap::new(),
        }
    }
}

impl<K: Hash + Eq + Clone, V> OrderedMap<K, V> {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn len(&self) -> usize {
        self.entries.len()
    }
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
    /// Inserts a key. An existing key keeps its position and gives back its old value.
    pub fn insert(&mut self, key: K, value: V) -> Option<V> {
        if let Some(&i) = self.index.get(&key) {
            return Some(std::mem::replace(&mut self.entries[i].1, value));
        }
        self.index.insert(key.clone(), self.entries.len());
        self.entries.push((key, value));
        None
    }
    pub fn get<Q>(&self, key: &Q) -> Option<&V>
    where
        K: Borrow<Q>,
        Q: Hash + Eq + ?Sized,
    {
        self.index.get(key).map(|&i| &self.entries[i].1)
    }
    pub fn get_mut<Q>(&mut self, key: &Q) -> Option<&mut V>
    where
        K: Borrow<Q>,
        Q: Hash + Eq + ?Sized,
    {
        let i = *self.index.get(key)?;
        Some(&mut self.entries[i].1)
    }
    pub fn contains_key<Q>(&self, key: &Q) -> bool
    where
        K: Borrow<Q>,
        Q: Hash + Eq + ?Sized,
    {
        self.index.contains_key(key)
    }
    /// Removes a key and keeps the order of the rest (linear in the entries after it).
    pub fn remove<Q>(&mut self, key: &Q) -> Option<V>
    where
        K: Borrow<Q>,
        Q: Hash + Eq + ?Sized,
    {
        let i = self.index.remove(key)?;
        let (_, value) = self.entries.remove(i);
        for (k, _) in &self.entries[i..] {
            if let Some(slot) = self.index.get_mut::<K>(k) {
                *slot -= 1;
            }
        }
        Some(value)
    }
    pub fn get_index(&self, i: usize) -> Option<(&K, &V)> {
        self.entries.get(i).map(|(k, v)| (k, v))
    }
    pub fn iter(&self) -> impl Iterator<Item = (&K, &V)> {
        self.entries.iter().map(|(k, v)| (k, v))
    }
    /// Empties the map and gives its entries in order: how a caller takes the values apart
    /// without dropping them here.
    pub fn take_entries(&mut self) -> Vec<(K, V)> {
        self.index.clear();
        std::mem::take(&mut self.entries)
    }
    pub fn keys(&self) -> impl Iterator<Item = &K> {
        self.entries.iter().map(|(k, _)| k)
    }
    pub fn values(&self) -> impl Iterator<Item = &V> {
        self.entries.iter().map(|(_, v)| v)
    }
}

impl<K: Hash + Eq + Clone, V> FromIterator<(K, V)> for OrderedMap<K, V> {
    fn from_iter<I: IntoIterator<Item = (K, V)>>(iter: I) -> Self {
        let mut m = OrderedMap::new();
        for (k, v) in iter {
            m.insert(k, v);
        }
        m
    }
}

/// Equal when the entries are equal in the same order.
impl<K: PartialEq, V: PartialEq> PartialEq for OrderedMap<K, V> {
    fn eq(&self, other: &Self) -> bool {
        self.entries == other.entries
    }
}

impl<K: std::fmt::Debug, V: std::fmt::Debug> std::fmt::Debug for OrderedMap<K, V> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_map().entries(self.entries.iter().map(|(k, v)| (k, v))).finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn from_iter_and_equality_are_order_sensitive() {
        let a: OrderedMap<String, i32> = [("a".to_string(), 1), ("b".to_string(), 2)].into_iter().collect();
        let b: OrderedMap<String, i32> = [("b".to_string(), 2), ("a".to_string(), 1)].into_iter().collect();
        let c = a.clone();
        assert_eq!(a, c);
        assert_ne!(a, b);
        assert_eq!(format!("{a:?}"), "{\"a\": 1, \"b\": 2}");
        let dup: OrderedMap<String, i32> = [("a".to_string(), 1), ("a".to_string(), 3)].into_iter().collect();
        assert_eq!(dup.len(), 1);
        assert_eq!(dup.get("a"), Some(&3));
    }

    #[test]
    fn take_entries_empties_the_map_and_gives_the_entries_in_order() {
        let mut m: OrderedMap<String, i32> = [("b".to_string(), 1), ("a".to_string(), 2)].into_iter().collect();
        let taken = m.take_entries();
        assert_eq!(taken, [("b".to_string(), 1), ("a".to_string(), 2)]);
        assert!(m.is_empty());
        assert_eq!(m.get("b"), None);
        m.insert("c".to_string(), 3);
        assert_eq!(m.len(), 1);
    }

    #[test]
    fn iterates_in_insertion_order() {
        let mut m = OrderedMap::new();
        for (i, k) in ["z", "a", "m", "b"].iter().enumerate() {
            assert_eq!(m.insert(k.to_string(), i), None);
        }
        assert_eq!(m.keys().map(String::as_str).collect::<Vec<_>>(), ["z", "a", "m", "b"]);
        assert_eq!(m.values().copied().collect::<Vec<_>>(), [0, 1, 2, 3]);
        assert_eq!(m.len(), 4);
        assert!(!m.is_empty());
    }

    #[test]
    fn reinsert_keeps_position_and_returns_old() {
        let mut m = OrderedMap::new();
        m.insert("a".to_string(), 1);
        m.insert("b".to_string(), 2);
        assert_eq!(m.insert("a".to_string(), 9), Some(1));
        assert_eq!(
            m.iter().map(|(k, v)| (k.as_str(), *v)).collect::<Vec<_>>(),
            [("a", 9), ("b", 2)]
        );
    }

    #[test]
    fn lookup_by_borrowed_key() {
        let mut m = OrderedMap::new();
        m.insert("a".to_string(), 1);
        assert_eq!(m.get("a"), Some(&1));
        assert_eq!(m.get("x"), None);
        assert!(m.contains_key("a") && !m.contains_key("x"));
        *m.get_mut("a").unwrap() += 5;
        assert_eq!(m.get("a"), Some(&6));
    }

    #[test]
    fn remove_keeps_order_and_fixes_the_index() {
        let mut m = OrderedMap::new();
        for (i, k) in ["a", "b", "c", "d"].iter().enumerate() {
            m.insert(k.to_string(), i);
        }
        assert_eq!(m.remove("b"), Some(1));
        assert_eq!(m.remove("b"), None);
        assert_eq!(m.keys().map(String::as_str).collect::<Vec<_>>(), ["a", "c", "d"]);
        assert_eq!(m.get("c"), Some(&2));
        assert_eq!(m.get("d"), Some(&3));
        assert_eq!(m.get_index(1), Some((&"c".to_string(), &2)));
        assert_eq!(m.get_index(3), None);
        m.insert("b".to_string(), 7);
        assert_eq!(m.keys().last().map(String::as_str), Some("b"));
    }
}
