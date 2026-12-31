/// A Ubi map: unique keys in insertion order. Build one with `UbiMap::from(entries)`
/// or `insert`. The interpreter and generated Rust share this file.
pub struct UbiMap<K, V> {
    entries: Vec<(K, V)>,
    index: std::sync::OnceLock<MapIndex>,
    scanned: std::sync::atomic::AtomicBool,
}

/// Finds entries by hash. A slot holds a position plus one, or zero when it is empty.
#[derive(Clone)]
struct MapIndex {
    slots: Vec<usize>,
    hasher: std::collections::hash_map::RandomState,
}

impl MapIndex {
    fn new<K: std::hash::Hash + PartialEq, V>(entries: &[(K, V)]) -> Self {
        let mut index = Self {
            slots: vec![0; (entries.len() * 2).next_power_of_two()],
            hasher: Default::default(),
        };
        for (at, (key, _)) in entries.iter().enumerate() {
            let slot = index.slot(entries, key);
            // The first of two equal keys wins, as in a scan.
            if index.slots[slot] == 0 {
                index.slots[slot] = at + 1;
            }
        }
        index
    }

    /// The slot that holds `key`, or the empty slot where it belongs. Half of the
    /// slots stay empty, so the search ends.
    fn slot<K: std::hash::Hash + PartialEq, V>(&self, entries: &[(K, V)], key: &K) -> usize {
        let last = self.slots.len() - 1;
        let mut slot = std::hash::BuildHasher::hash_one(&self.hasher, key) as usize & last;
        while self.slots[slot] != 0 && entries[self.slots[slot] - 1].0 != *key {
            slot = (slot + 1) & last;
        }
        slot
    }
}

impl<K, V> UbiMap<K, V> {
    pub fn entries(&self) -> &[(K, V)] {
        &self.entries
    }
    pub fn into_entries(self) -> Vec<(K, V)> {
        self.entries
    }
    pub fn len(&self) -> usize {
        self.entries.len()
    }
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

impl<K: std::hash::Hash + PartialEq, V> UbiMap<K, V> {
    pub fn get(&self, key: &K) -> Option<&V> {
        self.position(key).map(|at| &self.entries[at].1)
    }

    /// Replace the value of `key` where it is, or add the key at the end.
    pub fn insert(&mut self, key: K, value: V) {
        if let Some(at) = self.position(&key) {
            self.entries[at].1 = value;
            return;
        }
        self.entries.push((key, value));
        if let Some(index) = self.index.get_mut() {
            if self.entries.len() * 2 > index.slots.len() {
                *index = MapIndex::new(&self.entries);
            } else {
                let at = self.entries.len();
                let slot = index.slot(&self.entries, &self.entries[at - 1].0);
                index.slots[slot] = at;
            }
        }
    }

    pub fn remove(&mut self, key: &K) {
        let at = if self.index.get().is_some() {
            self.position(key)
        } else {
            self.scan(key)
        };
        if let Some(at) = at {
            // Later entries move, so their positions change.
            self.entries.remove(at);
            self.index = Default::default();
            self.scanned = Default::default();
        }
    }

    fn scan(&self, key: &K) -> Option<usize> {
        self.entries.iter().position(|entry| entry.0 == *key)
    }

    fn position(&self, key: &K) -> Option<usize> {
        let index = match self.index.get() {
            Some(index) => index,
            // An index pays off from the second search of a map that is not tiny.
            None if self.entries.len() <= 8
                || !self
                    .scanned
                    .swap(true, std::sync::atomic::Ordering::Relaxed) =>
            {
                return self.scan(key)
            }
            None => self.index.get_or_init(|| MapIndex::new(&self.entries)),
        };
        index.slots[index.slot(&self.entries, key)].checked_sub(1)
    }
}

/// The keys must be unique.
impl<K, V> From<Vec<(K, V)>> for UbiMap<K, V> {
    fn from(entries: Vec<(K, V)>) -> Self {
        Self {
            entries,
            index: Default::default(),
            scanned: Default::default(),
        }
    }
}
impl<K, V> Default for UbiMap<K, V> {
    fn default() -> Self {
        Vec::new().into()
    }
}
impl<K: Clone, V: Clone> Clone for UbiMap<K, V> {
    fn clone(&self) -> Self {
        Self {
            entries: self.entries.clone(),
            index: self.index.clone(),
            scanned: self
                .scanned
                .load(std::sync::atomic::Ordering::Relaxed)
                .into(),
        }
    }
}
impl<K: std::fmt::Debug, V: std::fmt::Debug> std::fmt::Debug for UbiMap<K, V> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("UbiMap").field(&self.entries).finish()
    }
}
/// Order does not matter.
impl<K: std::hash::Hash + PartialEq, V: PartialEq> PartialEq for UbiMap<K, V> {
    fn eq(&self, other: &Self) -> bool {
        self.len() == other.len()
            && self
                .entries
                .iter()
                .zip(&other.entries)
                .all(|(entry, same_place)| {
                    entry == same_place || other.get(&entry.0) == Some(&entry.1)
                })
    }
}
