//! Sidebar tabs (spec/tabs.json).

use std::collections::HashSet;

use crate::item::ItemFlag;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Tab {
    All,
    Blocks,
    Tools,
    Weapons,
    Armor,
    Food,
    Books,
    AutoStore,
}

impl Tab {
    pub const VALUES: [Tab; 8] = [
        Tab::All,
        Tab::Blocks,
        Tab::Tools,
        Tab::Weapons,
        Tab::Armor,
        Tab::Food,
        Tab::Books,
        Tab::AutoStore,
    ];

    /// The flag an item needs to appear in this tab (none for ALL and AUTO_STORE).
    pub fn flag(self) -> Option<ItemFlag> {
        match self {
            Tab::All | Tab::AutoStore => None,
            Tab::Blocks => Some(ItemFlag::Block),
            Tab::Tools => Some(ItemFlag::Tool),
            Tab::Weapons => Some(ItemFlag::Weapon),
            Tab::Armor => Some(ItemFlag::Armor),
            Tab::Food => Some(ItemFlag::Food),
            Tab::Books => Some(ItemFlag::Book),
        }
    }

    /// Whether an item with these flags is shown. ALL shows everything, AUTO_STORE nothing.
    pub fn shows(self, flags: &HashSet<ItemFlag>) -> bool {
        if self == Tab::All {
            return true;
        }
        self.flag().is_some_and(|f| flags.contains(&f))
    }

    /// The Java constant name, e.g. `AUTO_STORE`.
    pub fn name(self) -> &'static str {
        match self {
            Tab::All => "ALL",
            Tab::Blocks => "BLOCKS",
            Tab::Tools => "TOOLS",
            Tab::Weapons => "WEAPONS",
            Tab::Armor => "ARMOR",
            Tab::Food => "FOOD",
            Tab::Books => "BOOKS",
            Tab::AutoStore => "AUTO_STORE",
        }
    }

    /// Like Java's `valueOf`: the exact constant name.
    pub fn from_name(name: &str) -> Option<Self> {
        Self::VALUES.into_iter().find(|v| v.name() == name)
    }
}
