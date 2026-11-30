//! Sorting of sidebar entries (spec/sorting.json).

use std::cmp::Ordering;

use crate::jstring::{compare, lower, namespace, path};

/// Sidebar order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SortOrder {
    Amount,
    Name,
    Recent,
    Mod,
}

impl SortOrder {
    pub const VALUES: [SortOrder; 4] = [
        SortOrder::Amount,
        SortOrder::Name,
        SortOrder::Recent,
        SortOrder::Mod,
    ];

    /// The following order, wrapping around.
    pub fn next(self) -> Self {
        Self::VALUES[(self as usize + 1) % Self::VALUES.len()]
    }

    /// The Java constant name, e.g. `AMOUNT`.
    pub fn name(self) -> &'static str {
        match self {
            SortOrder::Amount => "AMOUNT",
            SortOrder::Name => "NAME",
            SortOrder::Recent => "RECENT",
            SortOrder::Mod => "MOD",
        }
    }

    /// Like Java's `valueOf`: the exact constant name.
    pub fn from_name(name: &str) -> Option<Self> {
        Self::VALUES.into_iter().find(|v| v.name() == name)
    }
}

/// One sortable sidebar entry carrying any value.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct SortEntry<T> {
    pub value: T,
    pub id: String,
    pub name: String,
    pub amount: i64,
    pub changed: i64,
}

impl<T> SortEntry<T> {
    pub fn new(
        value: T,
        id: impl Into<String>,
        name: impl Into<String>,
        amount: i64,
        changed: i64,
    ) -> Self {
        Self {
            value,
            id: id.into(),
            name: name.into(),
            amount,
            changed,
        }
    }
}

fn by_lower(a: &str, b: &str) -> Ordering {
    compare(&lower(a), &lower(b))
}

/// The full comparator of an order, including the tie-break (id, then name, case-insensitive).
pub fn compare_entries<T>(order: SortOrder, a: &SortEntry<T>, b: &SortEntry<T>) -> Ordering {
    let main = match order {
        SortOrder::Amount => b.amount.cmp(&a.amount),
        SortOrder::Name => by_lower(&a.name, &b.name),
        SortOrder::Recent => b.changed.cmp(&a.changed),
        SortOrder::Mod => by_lower(namespace(&a.id), namespace(&b.id))
            .then_with(|| by_lower(path(&a.id), path(&b.id))),
    };
    main.then_with(|| by_lower(&a.id, &b.id))
        .then_with(|| by_lower(&a.name, &b.name))
}

/// Sorted copy (stable); `reversed` flips the whole result.
pub fn sort<T: Clone>(
    entries: &[SortEntry<T>],
    order: SortOrder,
    reversed: bool,
) -> Vec<SortEntry<T>> {
    let mut out = entries.to_vec();
    out.sort_by(|a, b| compare_entries(order, a, b));
    if reversed {
        out.reverse();
    }
    out
}
