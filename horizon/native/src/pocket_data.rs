//! One player's infinite inventory in one world: items, auto-store rules, UI settings (Java
//! `PocketData`), and its NBT form, field for field the Java mod's.

use mod_api::{Compound, ItemStack, Tag};

use crate::items::PocketKey;
use crate::rule::{Rule, RuleList, RuleMode};
use crate::sorting::SortOrder;
use crate::storage::Storage;
use crate::tab::Tab;

const VERSION: i32 = 1;

#[derive(Debug, Clone)]
pub struct PocketData {
    storage: Storage<PocketKey>,
    rules: RuleList,
    auto_store: bool,
    sort: SortOrder,
    reversed: bool,
    tab: Tab,
    settings_dirty: bool,
}

impl PocketData {
    pub fn new(limit_per_item: i64, limit_total: i64) -> Self {
        Self {
            storage: Storage::new(limit_per_item.max(0), limit_total.max(0))
                .expect("limits are not negative"),
            rules: RuleList::EMPTY_WHITELIST,
            auto_store: true,
            sort: SortOrder::Amount,
            reversed: false,
            tab: Tab::All,
            settings_dirty: false,
        }
    }

    pub fn storage(&self) -> &Storage<PocketKey> {
        &self.storage
    }

    pub fn storage_mut(&mut self) -> &mut Storage<PocketKey> {
        &mut self.storage
    }

    pub fn rules(&self) -> &RuleList {
        &self.rules
    }

    pub fn set_rules(&mut self, rules: RuleList) {
        self.rules = rules;
        self.settings_dirty = true;
    }

    /// Adds a valid rule unless one with the same text exists.
    pub fn add_rule(&mut self, text: &str) -> bool {
        let Ok(rule) = Rule::parse(text) else {
            return false;
        };
        let next = self.rules.with_rule(rule);
        if next == self.rules {
            return false;
        }
        self.set_rules(next);
        true
    }

    pub fn remove_rule(&mut self, text: &str) -> bool {
        let next = self.rules.without_rule(crate_trim(text));
        if next.rules.len() == self.rules.rules.len() {
            return false;
        }
        self.set_rules(next);
        true
    }

    pub fn set_mode(&mut self, mode: RuleMode) {
        self.set_rules(self.rules.with_mode(mode));
    }

    pub fn auto_store(&self) -> bool {
        self.auto_store
    }

    pub fn set_auto_store(&mut self, value: bool) {
        self.auto_store = value;
        self.settings_dirty = true;
    }

    pub fn sort(&self) -> SortOrder {
        self.sort
    }

    pub fn reversed(&self) -> bool {
        self.reversed
    }

    pub fn tab(&self) -> Tab {
        self.tab
    }

    pub fn set_view(&mut self, sort: SortOrder, reversed: bool, tab: Tab) {
        self.sort = sort;
        self.reversed = reversed;
        self.tab = tab;
        self.settings_dirty = true;
    }

    pub fn is_dirty(&self) -> bool {
        self.settings_dirty || self.storage.is_dirty()
    }

    pub fn clear_dirty(&mut self) {
        self.settings_dirty = false;
        self.storage.clear_dirty();
    }

    /// The NBT root. `encode` turns a stack into vanilla's `ItemStack.CODEC` form; a stack it
    /// cannot encode is left out, as in Java.
    pub fn save(&self, encode: &dyn Fn(&ItemStack) -> Option<Compound>) -> Compound {
        let mut root = Compound::new();
        put(&mut root, "version", Tag::Int(VERSION));
        let mut items = Vec::new();
        for key in self.storage.keys() {
            let Some(stack) = encode(key.stack()) else {
                continue;
            };
            let mut entry = Compound::new();
            put(&mut entry, "item", Tag::Compound(stack));
            put(&mut entry, "amount", Tag::Long(self.storage.amount(&key)));
            put(&mut entry, "changed", Tag::Long(self.storage.changed(&key)));
            items.push(Tag::Compound(entry));
        }
        put(&mut root, "items", Tag::List(items));
        let rules = self
            .rules
            .texts()
            .iter()
            .map(|t| Tag::String(t.as_str().into()))
            .collect();
        put(&mut root, "rules", Tag::List(rules));
        put(&mut root, "mode", string(self.rules.mode.name()));
        put(&mut root, "autoStore", Tag::Byte(i8::from(self.auto_store)));
        put(&mut root, "sort", string(self.sort.name()));
        put(&mut root, "reversed", Tag::Byte(i8::from(self.reversed)));
        put(&mut root, "tab", string(self.tab.name()));
        root
    }

    /// Reads what is valid and skips the rest (unknown items from removed mods, broken rules).
    pub fn load(
        root: &Compound,
        decode: &dyn Fn(&Compound) -> Option<ItemStack>,
        limit_per_item: i64,
        limit_total: i64,
    ) -> Self {
        let mut data = Self::new(limit_per_item, limit_total);
        for tag in list(root, "items") {
            let Tag::Compound(entry) = tag else {
                continue;
            };
            let Some(Tag::Compound(item)) = get(entry, "item") else {
                continue;
            };
            if let Some(stack) = decode(item) {
                data.storage.restore(
                    PocketKey::of(&stack),
                    long(entry, "amount"),
                    long(entry, "changed"),
                );
            }
        }
        let rules = list(root, "rules")
            .iter()
            .filter_map(|t| match t {
                Tag::String(s) => Some(s.to_string_lossy()),
                _ => None,
            })
            .filter_map(|s| Rule::parse(&s).ok())
            .collect();
        let mode = RuleMode::from_name(&str_of(root, "mode")).unwrap_or(RuleMode::Whitelist);
        data.rules = RuleList::new(mode, rules);
        data.auto_store = bool_of(root, "autoStore", true);
        data.sort = SortOrder::from_name(&str_of(root, "sort")).unwrap_or(SortOrder::Amount);
        data.reversed = bool_of(root, "reversed", false);
        data.tab = Tab::from_name(&str_of(root, "tab")).unwrap_or(Tab::All);
        data
    }
}

fn crate_trim(text: &str) -> &str {
    text.trim_matches(|c: char| c <= ' ')
}

fn put(c: &mut Compound, key: &str, value: Tag) {
    c.insert(key.into(), value);
}

pub(crate) fn get<'a>(c: &'a Compound, key: &str) -> Option<&'a Tag> {
    lookup(c, key)
}

/// `Compound` is keyed by the SDK's `JavaString`, which the API does not name.
fn lookup<'a, K: Ord + for<'s> From<&'s str>>(
    c: &'a std::collections::BTreeMap<K, Tag>,
    key: &str,
) -> Option<&'a Tag> {
    c.get(&K::from(key))
}

fn string(s: &str) -> Tag {
    Tag::String(s.into())
}

fn list<'a>(c: &'a Compound, key: &str) -> &'a [Tag] {
    match get(c, key) {
        Some(Tag::List(items)) => items,
        _ => &[],
    }
}

/// `getLongOr(key, 0)`: any numeric tag.
fn long(c: &Compound, key: &str) -> i64 {
    match get(c, key) {
        Some(Tag::Byte(v)) => i64::from(*v),
        Some(Tag::Short(v)) => i64::from(*v),
        Some(Tag::Int(v)) => i64::from(*v),
        Some(Tag::Long(v)) => *v,
        _ => 0,
    }
}

fn bool_of(c: &Compound, key: &str, def: bool) -> bool {
    match get(c, key) {
        Some(Tag::Byte(v)) => *v != 0,
        Some(Tag::Short(v)) => *v != 0,
        Some(Tag::Int(v)) => *v != 0,
        Some(Tag::Long(v)) => *v != 0,
        _ => def,
    }
}

fn str_of(c: &Compound, key: &str) -> String {
    match get(c, key) {
        Some(Tag::String(s)) => s.to_string_lossy(),
        _ => String::new(),
    }
}
