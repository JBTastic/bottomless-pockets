//! What the server does for the client's intents (Java `PocketActions`). Every function checks
//! everything itself: the client may send anything.
//!
//! The game is reached through [`PlayerSide`], so the logic runs the same against the real host
//! ([`crate::host_side::HostPlayer`]) and against the tests' fake.

use mod_api::ItemStack;

use crate::config::PocketsConfig;
use crate::item::ItemInfo;
use crate::items::{self, ItemFacts, PocketKey};
use crate::pocket_data::PocketData;

/// One player's view of the game for the actions: the open menu's slots and cursor, the
/// inventory and the main hand. Writes return how many items actually moved.
pub trait PlayerSide {
    fn facts(&self) -> &dyn ItemFacts;
    /// The open menu's cursor stack.
    fn carried(&mut self) -> Option<ItemStack>;
    /// Puts up to `n` of `key` onto the cursor.
    fn give_carried(&mut self, key: &PocketKey, n: u32) -> u32;
    /// Takes up to `n` off the cursor.
    fn take_carried(&mut self, n: u32) -> u32;
    fn slot_count(&mut self) -> usize;
    fn slot(&mut self, index: usize) -> Option<ItemStack>;
    /// `slot.hasItem() && slot.mayPickup(player)` and not a result slot.
    fn slot_storable(&mut self, index: usize) -> bool;
    /// Takes up to `n` out of slot `index`.
    fn take_slot(&mut self, index: usize, n: u32) -> u32;
    /// `Inventory.add`: puts up to `n` of `key` into the inventory.
    fn add_to_inventory(&mut self, key: &PocketKey, n: u32) -> u32;
    /// How many of `key` `Inventory.add` would take, without changing anything.
    fn inventory_room(&mut self, key: &PocketKey, n: u32) -> u32;
    /// Takes up to `n` of `key` out of the main inventory and off hand.
    fn take_from_inventory(&mut self, key: &PocketKey, n: u32) -> u32;
    fn main_hand(&mut self) -> Option<ItemStack>;
    fn take_main_hand(&mut self, n: u32) -> u32;
    /// Main inventory slot `index` (0..36, 0..9 the hotbar), whatever menu is open.
    fn inventory_slot(&mut self, index: usize) -> Option<ItemStack>;
    /// Puts up to `n` of `key` into main inventory slot `index`.
    fn give_inventory_slot(&mut self, index: usize, key: &PocketKey, n: u32) -> u32;
    /// Takes up to `n` out of main inventory slot `index`.
    fn take_inventory_slot(&mut self, index: usize, n: u32) -> u32;
}

/// Main inventory slots (hotbar included) a client may name for a take or a parked cursor stack.
pub const INVENTORY_SLOTS: usize = 36;

/// Rule-facing info of a stack: tag candidates are the tags the player's rules and the
/// config's blacklist name.
pub fn rule_info(
    facts: &dyn ItemFacts,
    data: &PocketData,
    config: &PocketsConfig,
    stack: &ItemStack,
) -> ItemInfo {
    let blacklist = config.blacklist_rules();
    let tags = items::rule_tags([data.rules(), &blacklist]);
    items::info(facts, stack, String::new(), &tags, Vec::new())
}

/// Items on the blacklist are never stored (config).
pub fn allowed(
    facts: &dyn ItemFacts,
    data: &PocketData,
    config: &PocketsConfig,
    stack: &ItemStack,
) -> bool {
    !config
        .blacklist_rules()
        .is_listed(&rule_info(facts, data, config, stack))
}

/// How many of `count` × `key` the storage accepts (0 for blacklisted items).
fn accept(
    side: &dyn PlayerSide,
    data: &mut PocketData,
    config: &PocketsConfig,
    stack: &ItemStack,
    count: u32,
) -> u32 {
    if count == 0 || !allowed(side.facts(), data, config, stack) {
        return 0;
    }
    data.storage_mut()
        .insert(PocketKey::of(stack), i64::from(count)) as u32
}

/// Gives `n` back to the storage after a move that took fewer than expected.
fn give_back(data: &mut PocketData, key: &PocketKey, n: u32) {
    if n > 0 {
        data.storage_mut().extract(key, i64::from(n), i32::MAX);
    }
}

/// Puts back `n` that were extracted but did not arrive.
fn put_back(data: &mut PocketData, key: &PocketKey, n: u32) {
    if n > 0 {
        data.storage_mut().insert(key.clone(), i64::from(n));
    }
}

/// How many of `key` a take (left: a stack, right: half of one) moves: no more than the cursor
/// still holds when it has the same item; `None` when the cursor holds something else.
fn take_amount(
    side: &mut dyn PlayerSide,
    data: &PocketData,
    key: &PocketKey,
    half: bool,
) -> Option<i64> {
    let max = side.facts().max_stack(key.stack()).max(1);
    let have = data.storage().amount(key);
    let want = if half {
        (have.min(i64::from(max)) + 1) / 2
    } else {
        i64::from(max)
    };
    match side.carried() {
        None => Some(want),
        Some(carried) if key.matches(&carried) => {
            let room = side
                .facts()
                .max_stack(&carried)
                .saturating_sub(carried.count());
            Some(want.min(i64::from(room)))
        }
        Some(_) => None,
    }
}

/// Takes a stack (or half of one) onto the cursor; only if the cursor is empty or holds the same
/// item. Returns whether anything changed.
pub fn take(side: &mut dyn PlayerSide, data: &mut PocketData, key: &PocketKey, half: bool) -> bool {
    let max = side.facts().max_stack(key.stack()).max(1);
    let Some(want) = take_amount(side, data, key, half) else {
        return false;
    };
    let n = data.storage_mut().extract(key, want, max as i32) as u32;
    if n == 0 {
        return false;
    }
    let given = side.give_carried(key, n);
    put_back(data, key, n - given.min(n));
    given > 0
}

/// The same take as [`take`], but into the empty main inventory slot `index`, from where the
/// client picks it up with a vanilla click: a write to the cursor alone never reaches the
/// client, a slot's does. The amount is the one `take` would put onto the cursor.
pub fn take_into_slot(
    side: &mut dyn PlayerSide,
    data: &mut PocketData,
    key: &PocketKey,
    half: bool,
    index: usize,
) -> bool {
    if index >= INVENTORY_SLOTS || side.inventory_slot(index).is_some() {
        return false;
    }
    let max = side.facts().max_stack(key.stack()).max(1);
    let Some(want) = take_amount(side, data, key, half) else {
        return false;
    };
    let n = data.storage_mut().extract(key, want, max as i32) as u32;
    if n == 0 {
        return false;
    }
    let given = side.give_inventory_slot(index, key, n).min(n);
    put_back(data, key, n - given);
    given > 0
}

/// Takes a stack straight into the player's inventory; what does not fit goes back.
pub fn take_to_inventory(
    side: &mut dyn PlayerSide,
    data: &mut PocketData,
    key: &PocketKey,
) -> bool {
    let max = side.facts().max_stack(key.stack()).max(1);
    let n = data.storage_mut().extract(key, i64::from(max), max as i32) as u32;
    if n == 0 {
        return false;
    }
    let added = side.add_to_inventory(key, n).min(n);
    put_back(data, key, n - added);
    true
}

/// Stores the cursor stack (as much as fits).
pub fn store_carried(
    side: &mut dyn PlayerSide,
    data: &mut PocketData,
    config: &PocketsConfig,
) -> u32 {
    let Some(carried) = side.carried() else {
        return 0;
    };
    let accepted = accept(side, data, config, &carried, carried.count());
    if accepted == 0 {
        return 0;
    }
    let taken = side.take_carried(accepted);
    give_back(
        data,
        &PocketKey::of(&carried),
        accepted - taken.min(accepted),
    );
    taken
}

/// Stores `parked`'s count of its item from main inventory slot `index`, no more: a cursor stack
/// the client first put down there with a vanilla click (see [`take_into_slot`] for why), where
/// the slot may have held some of the item already, or a Ctrl+click on an inventory slot (the
/// whole stack). It needs no menu handle, so it also works in workstations.
pub fn store_parked(
    side: &mut dyn PlayerSide,
    data: &mut PocketData,
    config: &PocketsConfig,
    index: usize,
    parked: &ItemStack,
) -> u32 {
    if index >= INVENTORY_SLOTS {
        return 0;
    }
    let Some(stack) = side.inventory_slot(index) else {
        return 0;
    };
    if !PocketKey::of(parked).matches(&stack) {
        return 0;
    }
    let count = parked.count().min(stack.count());
    let accepted = accept(side, data, config, &stack, count);
    if accepted == 0 {
        return 0;
    }
    let taken = side.take_inventory_slot(index, accepted).min(accepted);
    give_back(data, &PocketKey::of(&stack), accepted - taken);
    taken
}

/// Stores the stack in slot `index` of the open menu (never from result slots).
pub fn store_slot(
    side: &mut dyn PlayerSide,
    data: &mut PocketData,
    config: &PocketsConfig,
    index: i32,
) -> bool {
    if index < 0 || index as usize >= side.slot_count() {
        return false;
    }
    store_from(side, data, config, index as usize)
}

fn store_from(
    side: &mut dyn PlayerSide,
    data: &mut PocketData,
    config: &PocketsConfig,
    index: usize,
) -> bool {
    if !side.slot_storable(index) {
        return false;
    }
    let Some(stack) = side.slot(index) else {
        return false;
    };
    let accepted = accept(side, data, config, &stack, stack.count());
    if accepted == 0 {
        return false;
    }
    let taken = side.take_slot(index, accepted).min(accepted);
    // the slot gave less than expected: give the difference back
    give_back(data, &PocketKey::of(&stack), accepted - taken);
    true
}

/// Ctrl+double-click: stores every stack of the same item from all slots of the open menu. The
/// item is taken from the slot, else from `reference` (the first click already stored the slot's
/// stack), else from the cursor. Where the API gives no menu handle (workstations), every stack
/// of `reference`'s item in the main inventory.
pub fn store_matching(
    side: &mut dyn PlayerSide,
    data: &mut PocketData,
    config: &PocketsConfig,
    index: i32,
    reference: Option<&ItemStack>,
) -> bool {
    if side.slot_count() == 0 {
        // no menu handle (workstations): the main inventory, by the request's item
        let Some(key) = reference.map(PocketKey::of) else {
            return false;
        };
        let mut changed = false;
        for slot in 0..INVENTORY_SLOTS {
            if let Some(stack) = side.inventory_slot(slot).filter(|s| key.matches(s)) {
                changed |= store_parked(side, data, config, slot, &stack) > 0;
            }
        }
        return changed;
    }
    if index < 0 || index as usize >= side.slot_count() {
        return false;
    }
    let reference = side
        .slot(index as usize)
        .or_else(|| reference.cloned())
        .or_else(|| side.carried());
    let Some(reference) = reference else {
        return false;
    };
    let key = PocketKey::of(&reference);
    let mut changed = false;
    for slot in 0..side.slot_count() {
        if side.slot(slot).is_some_and(|s| key.matches(&s)) {
            changed |= store_from(side, data, config, slot);
        }
    }
    if side.carried().is_some_and(|c| key.matches(&c)) {
        changed |= store_carried(side, data, config) > 0;
    }
    changed
}

/// Stores the main-hand stack (`/pockets store`).
pub fn store_hand(side: &mut dyn PlayerSide, data: &mut PocketData, config: &PocketsConfig) -> u32 {
    let Some(hand) = side.main_hand() else {
        return 0;
    };
    let accepted = accept(side, data, config, &hand, hand.count());
    if accepted == 0 {
        return 0;
    }
    let taken = side.take_main_hand(accepted).min(accepted);
    give_back(data, &PocketKey::of(&hand), accepted - taken);
    taken
}

/// Auto-store decision and storing for `count` × `stack` on pickup (Java
/// `PocketActions.autoStore`): `inventory_full` means the vanilla inventory had no room; then
/// everything is stored if the config says so, otherwise only by the rules. Returns how many the
/// storage took; the caller removes them from where they were.
pub fn auto_store(
    facts: &dyn ItemFacts,
    data: &mut PocketData,
    config: &PocketsConfig,
    stack: &ItemStack,
    count: u32,
    inventory_full: bool,
) -> u32 {
    if !data.auto_store() || count == 0 {
        return 0;
    }
    let info = rule_info(facts, data, config, stack);
    let by_rules = data.rules().should_store(&info);
    let by_full = inventory_full && config.store_everything_when_full();
    if !by_rules && !by_full {
        return 0;
    }
    if config.blacklist_rules().is_listed(&info) {
        return 0;
    }
    data.storage_mut()
        .insert(PocketKey::of(stack), i64::from(count)) as u32
}

/// What a pickup hook should do with a ground stack.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PickupOutcome {
    /// Items to take back out of the inventory into the storage (already counted in `stored`).
    pub from_inventory: u32,
    /// How many of the ground stack's remainder the storage took.
    pub from_ground: u32,
    /// Everything stored, for the notice.
    pub stored: u32,
}

/// Before the pickup, when the inventory has no room at all for the stack (only then does the
/// pre-pickup hook act): the Java mixin's two passes, rules first, then "full".
pub fn pickup_without_room(
    facts: &dyn ItemFacts,
    data: &mut PocketData,
    config: &PocketsConfig,
    stack: &ItemStack,
) -> PickupOutcome {
    let count = stack.count();
    let by_rules = auto_store(facts, data, config, stack, count, false);
    let by_full = auto_store(facts, data, config, stack, count - by_rules, true);
    let stored = by_rules + by_full;
    PickupOutcome {
        from_inventory: 0,
        from_ground: stored,
        stored,
    }
}

/// After vanilla's `Inventory.add` took `taken` of `original` and left `remaining` on the ground:
/// the same result as the Java mixin, which stored by the rules before the add. What the rules
/// select comes back out of the inventory; a remainder that did not fit is stored by the rules or,
/// as the inventory is full, by the "store everything" setting.
pub fn pickup_after_add(
    facts: &dyn ItemFacts,
    data: &mut PocketData,
    config: &PocketsConfig,
    original: &ItemStack,
    taken: u32,
    remaining: u32,
) -> PickupOutcome {
    let mut out = PickupOutcome::default();
    // the rules' pass over the whole stack (the part in the inventory first)
    let by_rules = auto_store(facts, data, config, original, taken + remaining, false);
    out.from_inventory = by_rules.min(taken);
    out.from_ground = by_rules - out.from_inventory;
    // the "full" pass over what is still on the ground
    let left = remaining - out.from_ground;
    if left > 0 {
        out.from_ground += auto_store(facts, data, config, original, left, true);
    }
    out.stored = out.from_inventory + out.from_ground;
    out
}

#[cfg(test)]
pub(crate) mod tests;
