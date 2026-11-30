//! What search, rules and tabs know about an item.

use crate::jstring::{self, lower};

/// An item's ID `namespace:path`, display name, tags (`namespace:path`) and tooltip lines.
/// Everything is compared case-insensitively.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ItemInfo {
    pub id: String,
    pub name: String,
    pub tags: Vec<String>,
    pub tooltip: Vec<String>,
}

impl ItemInfo {
    pub fn new(
        id: impl Into<String>,
        name: impl Into<String>,
        tags: Vec<String>,
        tooltip: Vec<String>,
    ) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            tags,
            tooltip,
        }
    }

    /// An item without tooltip lines.
    pub fn without_tooltip(
        id: impl Into<String>,
        name: impl Into<String>,
        tags: Vec<String>,
    ) -> Self {
        Self::new(id, name, tags, Vec::new())
    }

    /// Namespace of the ID (`minecraft` if the ID has none).
    pub fn namespace(&self) -> &str {
        jstring::namespace(&self.id)
    }

    /// Path of the ID.
    pub fn path(&self) -> &str {
        jstring::path(&self.id)
    }

    /// Full ID with the default namespace added, lower case.
    pub fn full_id(&self) -> String {
        lower(&format!("{}:{}", self.namespace(), self.path()))
    }
}

/// Properties the mod derives from vanilla tags and data components (spec/tabs.json).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ItemFlag {
    Block,
    Tool,
    Weapon,
    Armor,
    Food,
    Book,
}

impl ItemFlag {
    pub const VALUES: [ItemFlag; 6] = [
        ItemFlag::Block,
        ItemFlag::Tool,
        ItemFlag::Weapon,
        ItemFlag::Armor,
        ItemFlag::Food,
        ItemFlag::Book,
    ];

    /// The Java constant name, e.g. `BLOCK`.
    pub fn name(self) -> &'static str {
        match self {
            ItemFlag::Block => "BLOCK",
            ItemFlag::Tool => "TOOL",
            ItemFlag::Weapon => "WEAPON",
            ItemFlag::Armor => "ARMOR",
            ItemFlag::Food => "FOOD",
            ItemFlag::Book => "BOOK",
        }
    }

    /// Like Java's `valueOf`: the exact constant name.
    pub fn from_name(name: &str) -> Option<Self> {
        Self::VALUES.into_iter().find(|v| v.name() == name)
    }
}
