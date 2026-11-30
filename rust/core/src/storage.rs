//! Infinite storage: key -> amount (`i64`), see spec/storage.json.
//!
//! Optional limits per item and in total (0 = none); amounts never overflow. Every accepted
//! change bumps a sequence counter stored per key (for "recently changed" sorting) and marks the
//! storage dirty.

use std::collections::HashMap;
use std::hash::Hash;

use crate::error::InvalidArgument;

#[derive(Debug, Clone, PartialEq, Eq)]
struct Slot {
    amount: i64,
    /// Insertion order, so `keys()` keeps the order of Java's `LinkedHashMap`.
    order: u64,
}

#[derive(Debug, Clone)]
pub struct Storage<K> {
    amounts: HashMap<K, Slot>,
    changed: HashMap<K, i64>,
    next_order: u64,
    limit_per_item: i64,
    limit_total: i64,
    total: i64,
    sequence: i64,
    dirty: bool,
}

impl<K: Eq + Hash + Clone> Storage<K> {
    /// Limits of 0 mean "no limit"; negative limits are rejected.
    pub fn new(limit_per_item: i64, limit_total: i64) -> Result<Self, InvalidArgument> {
        if limit_per_item < 0 || limit_total < 0 {
            return Err(InvalidArgument::new("limits must be >= 0"));
        }
        Ok(Self {
            amounts: HashMap::new(),
            changed: HashMap::new(),
            next_order: 0,
            limit_per_item,
            limit_total,
            total: 0,
            sequence: 0,
            dirty: false,
        })
    }

    fn put(&mut self, key: K, amount: i64) {
        if let Some(slot) = self.amounts.get_mut(&key) {
            slot.amount = amount;
        } else {
            let order = self.next_order;
            self.next_order += 1;
            self.amounts.insert(key, Slot { amount, order });
        }
    }

    /// Adds up to `count`; returns how many were accepted.
    pub fn insert(&mut self, key: K, count: i64) -> i64 {
        if count <= 0 {
            return 0;
        }
        let have = self.amount(&key);
        let mut accept = count.min(i64::MAX - have);
        if self.limit_per_item > 0 {
            accept = accept.min(0.max(self.limit_per_item - have));
        }
        if self.limit_total > 0 {
            accept = accept.min(0.max(self.limit_total - self.total));
        }
        if accept <= 0 {
            return 0;
        }
        self.put(key.clone(), have + accept);
        self.total = self.total.saturating_add(accept);
        self.touch(key);
        accept
    }

    /// Takes min(count, amount, max_stack); returns how many were taken.
    pub fn extract(&mut self, key: &K, count: i64, max_stack: i32) -> i64 {
        let have = self.amount(key);
        let take = count.min(have).min(i64::from(max_stack));
        if take <= 0 {
            return 0;
        }
        if have == take {
            self.amounts.remove(key);
        } else {
            self.put(key.clone(), have - take);
        }
        self.total = 0.max(self.total - take);
        self.touch(key.clone());
        take
    }

    fn touch(&mut self, key: K) {
        self.sequence = self.sequence.wrapping_add(1); // Java long arithmetic
        self.changed.insert(key, self.sequence);
        self.dirty = true;
    }

    /// Loads an entry from disk without marking the storage dirty.
    pub fn restore(&mut self, key: K, amount: i64, changed_at: i64) {
        if amount <= 0 {
            return;
        }
        let old = self.amount(&key);
        self.put(key.clone(), amount);
        self.changed.insert(key, changed_at);
        self.total = (self.total - old).max(0).saturating_add(amount);
        self.sequence = self.sequence.max(changed_at);
    }

    pub fn amount(&self, key: &K) -> i64 {
        self.amounts.get(key).map_or(0, |s| s.amount)
    }

    /// Last change counter of a key (0 = never).
    pub fn changed(&self, key: &K) -> i64 {
        self.changed.get(key).copied().unwrap_or(0)
    }

    /// Stored keys in insertion order.
    pub fn keys(&self) -> Vec<K> {
        let mut entries: Vec<(&K, u64)> = self.amounts.iter().map(|(k, s)| (k, s.order)).collect();
        entries.sort_by_key(|&(_, order)| order);
        entries.into_iter().map(|(k, _)| k.clone()).collect()
    }

    /// A copy of all amounts.
    pub fn snapshot(&self) -> HashMap<K, i64> {
        self.amounts
            .iter()
            .map(|(k, s)| (k.clone(), s.amount))
            .collect()
    }

    pub fn total(&self) -> i64 {
        self.total
    }

    pub fn is_empty(&self) -> bool {
        self.amounts.is_empty()
    }

    pub fn clear(&mut self) {
        if !self.amounts.is_empty() {
            self.amounts.clear();
            self.changed.clear();
            self.total = 0;
            self.dirty = true;
        }
    }

    pub fn is_dirty(&self) -> bool {
        self.dirty
    }

    pub fn clear_dirty(&mut self) {
        self.dirty = false;
    }

    pub fn mark_dirty(&mut self) {
        self.dirty = true;
    }
}
