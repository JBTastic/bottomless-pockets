//! Item kinds in the infinite inventory and what search, rules and tabs know about an item
//! (the Java mod's `ItemKey` and `ItemInfos`).

use std::collections::HashSet;
use std::hash::{Hash, Hasher};

use mod_api::text::TextContent;
use mod_api::{ComponentId, Host, Identifier, ItemResource, ItemStack, RegistryEntry, Tag, Text};

use crate::item::{ItemFlag, ItemInfo};
use crate::rule::{RuleKind, RuleList};

/// An item kind: the item plus its data components, count ignored (always stored as 1).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PocketKey(ItemStack);

impl PocketKey {
    pub fn of(stack: &ItemStack) -> Self {
        let mut one = stack.clone();
        one.set_count(1).expect("1 is a valid count");
        Self(one)
    }

    /// The kind as a stack of `count` (`None` for 0).
    pub fn to_stack(&self, count: u32) -> Option<ItemStack> {
        let mut stack = self.0.clone();
        stack.set_count(count).ok()?;
        Some(stack)
    }

    /// The kind as a stack of one.
    pub fn stack(&self) -> &ItemStack {
        &self.0
    }

    pub fn matches(&self, stack: &ItemStack) -> bool {
        self.0.is_stackable_with(stack)
    }
}

impl Hash for PocketKey {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.0.item().hash(state);
        self.0.damage_component().hash(state);
        self.0.components().map(|c| c.as_nbt()).hash(state);
    }
}

/// What the mod needs to know about items from the game. Implemented for the real host and by
/// the tests' fakes.
pub trait ItemFacts {
    /// Registered id, `namespace:path`.
    fn id(&self, stack: &ItemStack) -> String;
    /// Effective maximum stack size.
    fn max_stack(&self, stack: &ItemStack) -> u32;
    /// Whether the item is in tag `tag` (`namespace:path`); false when unknown.
    fn in_tag(&self, stack: &ItemStack, tag: &str) -> bool;
}

/// [`ItemFacts`] answered by the game.
pub struct HostFacts<'a>(pub &'a dyn Host);

impl ItemFacts for HostFacts<'_> {
    fn id(&self, stack: &ItemStack) -> String {
        stack.item().id(self.0)
    }

    fn max_stack(&self, stack: &ItemStack) -> u32 {
        let effective = ComponentId::new("minecraft:max_stack_size")
            .and_then(|id| ItemResource::of(stack).value(self.0, &id));
        match effective {
            Some(Tag::Int(n)) if n > 0 => n as u32,
            _ => self.0.max_stack_size(stack.item()).unwrap_or(64).max(1),
        }
    }

    fn in_tag(&self, stack: &ItemStack, tag: &str) -> bool {
        // Not `host.tags()`: that service is "Not on wasm" and faults in client hooks, which
        // makes Horizon stop the whole mod (sidebar gone, commands unknown). This host method
        // works on both sides and both targets.
        let (Ok(registry), Ok(item)) = (
            Identifier::parse("minecraft:item"),
            Identifier::parse(&stack.item().id(self.0)),
        ) else {
            return false;
        };
        self.0
            .registry_entry_in_tag(&RegistryEntry::new(registry, item), tag)
            .unwrap_or(false)
    }
}

/// The full tag ids (`namespace:path`) that `#tag` rules in `lists` name.
pub fn rule_tags<'a>(lists: impl IntoIterator<Item = &'a RuleList>) -> Vec<String> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for list in lists {
        for rule in &list.rules {
            if rule.kind == RuleKind::Tag && seen.insert(rule.value.clone()) {
                out.push(rule.value.clone());
            }
        }
    }
    out
}

/// What rules and search see of a stack. Horizon cannot list all tags of an item, so `tags` holds
/// the `candidates` (tags some rule or search term names) the item is in: for exact tag rules
/// this decides the same as the full list.
pub fn info(
    facts: &dyn ItemFacts,
    stack: &ItemStack,
    name: String,
    candidates: &[String],
    tooltip: Vec<String>,
) -> ItemInfo {
    let tags = candidates
        .iter()
        .filter(|t| facts.in_tag(stack, t))
        .cloned()
        .collect();
    ItemInfo::new(facts.id(stack), name, tags, tooltip)
}

/// A stack's name for chat, as `getHoverName` builds it: the `custom_name` component, else
/// `item_name` (every item has one, a translatable component), else the id. The server knows no
/// language, so the client translates it.
pub fn display_name(host: &dyn Host, stack: &ItemStack) -> Text {
    let resource = ItemResource::of(stack);
    ["minecraft:custom_name", "minecraft:item_name"]
        .into_iter()
        .filter_map(ComponentId::new)
        .find_map(|id| resource.value(host, &id).and_then(|tag| nbt_text(&tag)))
        .unwrap_or_else(|| Text::literal(stack.item().id(host)))
}

/// A text component in NBT form (a plain string, or `{text}` / `{translate, fallback, with}`).
pub fn nbt_text(tag: &Tag) -> Option<Text> {
    match tag {
        Tag::String(s) => Some(Text::literal(s.to_string_lossy())),
        Tag::Compound(c) => {
            let string = |key: &str| match crate::pocket_data::get(c, key) {
                Some(Tag::String(s)) => Some(s.to_string_lossy()),
                _ => None,
            };
            if let Some(key) = string("translate") {
                let arguments = match crate::pocket_data::get(c, "with") {
                    Some(Tag::List(items)) => items.iter().filter_map(nbt_text).collect(),
                    _ => Vec::new(),
                };
                return Some(Text::new(TextContent::Translatable {
                    key,
                    fallback: string("fallback"),
                    arguments,
                }));
            }
            string("text").map(Text::literal)
        }
        _ => None,
    }
}

/// Whether the stack's item places "its" block (oak_planks -> oak_planks).
pub fn is_block_item(host: &dyn Host, stack: &ItemStack) -> bool {
    host.item_block(stack.item())
        .is_some_and(|block| block.id(host) == stack.item().id(host))
}

/// The tab flags of a stack (Java `ItemInfos.flags`), from vanilla tags and data components.
pub fn flags(host: &dyn Host, stack: &ItemStack) -> HashSet<ItemFlag> {
    let facts = HostFacts(host);
    let tag = |t: &str| facts.in_tag(stack, t);
    let has = |c: &str| {
        ComponentId::new(c)
            .and_then(|id| ItemResource::of(stack).value(host, &id))
            .is_some()
    };
    let mut flags = HashSet::new();
    if is_block_item(host, stack) {
        flags.insert(ItemFlag::Block);
    }
    let sword = tag("minecraft:swords");
    if tag("minecraft:pickaxes")
        || tag("minecraft:axes")
        || tag("minecraft:shovels")
        || tag("minecraft:hoes")
        || has("minecraft:tool") && !sword
    {
        flags.insert(ItemFlag::Tool);
    }
    if sword
        || tag("minecraft:axes")
        || tag("minecraft:spears")
        || tag("minecraft:enchantable/mace")
        || tag("minecraft:enchantable/trident")
        || tag("minecraft:enchantable/bow")
        || tag("minecraft:enchantable/crossbow")
    {
        flags.insert(ItemFlag::Weapon);
    }
    if ItemResource::of(stack)
        .equippable_slot(host)
        .is_some_and(|slot| armor_slot(&slot))
    {
        flags.insert(ItemFlag::Armor);
    }
    if has("minecraft:food") || has("minecraft:potion_contents") || has("minecraft:consumable") {
        flags.insert(ItemFlag::Food);
    }
    if has("minecraft:stored_enchantments") {
        flags.insert(ItemFlag::Book);
    }
    flags
}

/// `EquipmentSlot.Type.HUMANOID_ARMOR`: head, chest, legs, feet (not body, saddle or hands).
pub fn armor_slot(slot: &str) -> bool {
    matches!(
        slot.trim_start_matches("minecraft:"),
        "head" | "chest" | "legs" | "feet"
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rule::RuleMode;

    #[test]
    fn rule_tags_lists_each_tag_once() {
        let a = RuleList::parse(RuleMode::Whitelist, &["#planks", "dirt", "!#logs"]).unwrap();
        let b = RuleList::parse(RuleMode::Whitelist, &["#minecraft:planks", "#c:ores"]).unwrap();
        assert_eq!(
            rule_tags([&a, &b]),
            ["minecraft:planks", "minecraft:logs", "c:ores"]
        );
    }

    #[test]
    fn text_components_from_nbt() {
        let mut c = mod_api::Compound::new();
        c.insert(
            "translate".into(),
            Tag::String("block.minecraft.dirt".into()),
        );
        let text = nbt_text(&Tag::Compound(c)).unwrap();
        assert!(matches!(
            text.content,
            TextContent::Translatable { ref key, .. } if key == "block.minecraft.dirt"
        ));
        let mut c = mod_api::Compound::new();
        c.insert("text".into(), Tag::String("My Box".into()));
        assert_eq!(nbt_text(&Tag::Compound(c)), Some(Text::literal("My Box")));
        assert_eq!(nbt_text(&Tag::String("x".into())), Some(Text::literal("x")));
        assert_eq!(nbt_text(&Tag::Int(1)), None);
    }

    #[test]
    fn armor_slots() {
        assert!(armor_slot("head") && armor_slot("minecraft:feet"));
        assert!(!armor_slot("body") && !armor_slot("mainhand") && !armor_slot("saddle"));
    }
}
