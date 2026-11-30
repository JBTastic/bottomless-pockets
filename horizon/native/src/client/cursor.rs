//! Takes onto and stores from the cursor through a main inventory slot.
//!
//! Horizon never sends the client a server's write to the cursor alone (`ItemPlace::PlayerCursor`
//! has no sync, unlike a slot's write), so the Java way, where the server moves the cursor stack,
//! left the client with a ghost: the stored stack still on its cursor, or a taken one missing.
//! Instead the client moves its cursor with real vanilla clicks (`MenuRef::click`: client
//! prediction plus `ContainerClick`), and the server only ever writes a slot:
//!
//! - Store the cursor: click it onto a free main inventory slot (or onto one holding the same
//!   item with room), then ask the server to store that many from the slot.
//! - Take onto the cursor: ask the server to take into an empty main inventory slot; once the
//!   slot shows the stack (a later tick), click it up. With the same item already on the cursor,
//!   click twice: put the cursor down onto it, then pick everything up.
//!
//! The click and the request go out in the same tick on the same connection, in that order.
//!
//! Without a slot to go through, the Java request on the cursor goes out, followed (once the
//! server answered it) by a click that changes nothing: a Shift-click on an empty slot. The
//! server answers every click whose cursor differs from its own with `SetCursorItem`
//! (`handleContainerClick`), which corrects the client's cursor. Only a menu without a single
//! empty slot is left with the ghost.

use mod_api::{ClientHost, ItemStack, MenuClick, MenuRef, MenuSlotKind, MouseButton};

use crate::actions::INVENTORY_SLOTS;
use crate::items::{HostFacts, ItemFacts, PocketKey};

/// Ticks to wait for a taken stack to show in its slot before giving up (it then stays there).
pub const PICKUP_TICKS: u32 = 100;

/// A take into a slot that still has to be clicked onto the cursor.
#[derive(Debug, Clone, PartialEq)]
pub struct PendingPickup {
    pub menu: MenuRef,
    /// The menu slot showing the inventory slot the server takes into.
    pub menu_slot: usize,
    pub key: ItemStack,
    /// The cursor held the same item: put it down there first, then pick everything up.
    pub twice: bool,
    pub ticks_left: u32,
}

/// The menu's main inventory slots as (menu slot, inventory index): the main inventory first,
/// then the hotbar, so the held item does not flicker.
pub fn inventory_slots(kinds: &[MenuSlotKind]) -> Vec<(usize, usize)> {
    let mut slots: Vec<(usize, usize)> = kinds
        .iter()
        .enumerate()
        .filter_map(|(menu_slot, kind)| match kind {
            MenuSlotKind::Player(i) if (*i as usize) < INVENTORY_SLOTS => {
                Some((menu_slot, *i as usize))
            }
            _ => None,
        })
        .collect();
    slots.sort_by_key(|&(_, inv)| (inv < 9, inv));
    slots
}

/// An empty main inventory slot, for a take.
pub fn free_slot(kinds: &[MenuSlotKind], slots: &[Option<ItemStack>]) -> Option<(usize, usize)> {
    inventory_slots(kinds)
        .into_iter()
        .find(|&(menu_slot, _)| matches!(slots.get(menu_slot), Some(None)))
}

/// Where to put the cursor stack down: an empty main inventory slot, else one holding the same
/// item with room for all of it (`max` is the item's stack size).
pub fn park_slot(
    kinds: &[MenuSlotKind],
    slots: &[Option<ItemStack>],
    carried: &ItemStack,
    max: u32,
) -> Option<(usize, usize)> {
    free_slot(kinds, slots).or_else(|| {
        let key = PocketKey::of(carried);
        inventory_slots(kinds).into_iter().find(|&(menu_slot, _)| {
            slots.get(menu_slot).cloned().flatten().is_some_and(|s| {
                key.matches(&s) && s.count().saturating_add(carried.count()) <= max
            })
        })
    })
}

/// The open menu, its slot kinds and stacks.
fn read_menu(
    host: &dyn ClientHost,
) -> Option<(MenuRef, Vec<MenuSlotKind>, Vec<Option<ItemStack>>)> {
    let menu = host.local_player()?.container_menu(host)?;
    let kinds = menu.slot_kinds(host)?;
    let slots = (0..kinds.len())
        .map(|i| menu.slot(host, i).flatten())
        .collect();
    Some((menu, kinds, slots))
}

pub fn carried(host: &dyn ClientHost) -> Option<ItemStack> {
    let menu = host.local_player()?.container_menu(host)?;
    menu.carried(host).flatten()
}

/// Puts the cursor stack down onto a main inventory slot with a vanilla click. Returns the
/// inventory index and the stack put down; None (nothing clicked) without a cursor stack or a
/// slot with room.
pub fn park_cursor(host: &mut dyn ClientHost) -> Option<(usize, ItemStack)> {
    let carried = carried(host)?;
    let (menu, kinds, slots) = read_menu(host)?;
    let max = HostFacts(host).max_stack(&carried);
    let (menu_slot, inv) = park_slot(&kinds, &slots, &carried, max)?;
    let click = MenuClick::Pickup {
        slot: Some(menu_slot),
        button: MouseButton::Left,
    };
    menu.click(host, &[click]).then_some((inv, carried))
}

/// A Shift-click on an empty slot: it moves nothing, and the server's answer brings the client's
/// cursor in line with the server's. Returns whether it went out.
pub fn resync_cursor(host: &mut dyn ClientHost) -> bool {
    let Some((menu, _, slots)) = read_menu(host) else {
        return false;
    };
    let Some(slot) = empty_slot(&slots) else {
        return false;
    };
    menu.click(host, &[MenuClick::QuickMove { slot }])
}

/// The first empty menu slot.
pub fn empty_slot(slots: &[Option<ItemStack>]) -> Option<usize> {
    slots.iter().position(Option::is_none)
}

/// Plans a take onto the cursor: the inventory index to take into, and the pickup to do once the
/// stack shows there. None without an empty main inventory slot, or with another item on the
/// cursor (the server refuses that take anyway).
pub fn plan_take(host: &dyn ClientHost, key: &ItemStack) -> Option<(usize, PendingPickup)> {
    let carried = carried(host);
    if carried
        .as_ref()
        .is_some_and(|c| !PocketKey::of(key).matches(c))
    {
        return None;
    }
    let (menu, kinds, slots) = read_menu(host)?;
    let (menu_slot, inv) = free_slot(&kinds, &slots)?;
    Some((
        inv,
        PendingPickup {
            menu,
            menu_slot,
            key: key.clone(),
            twice: carried.is_some(),
            ticks_left: PICKUP_TICKS,
        },
    ))
}

/// One tick of a pending pickup: clicks the stack up once it shows. Returns the pickup while it
/// still waits.
pub fn advance(host: &mut dyn ClientHost, mut pending: PendingPickup) -> Option<PendingPickup> {
    let menu = host.local_player()?.container_menu(host)?;
    if menu != pending.menu {
        return None;
    }
    let there = menu.slot(host, pending.menu_slot).flatten();
    if there.is_some_and(|s| PocketKey::of(&pending.key).matches(&s)) {
        let click = MenuClick::Pickup {
            slot: Some(pending.menu_slot),
            button: MouseButton::Left,
        };
        let clicks = if pending.twice {
            vec![click.clone(), click]
        } else {
            vec![click]
        };
        menu.click(host, &clicks);
        return None;
    }
    pending.ticks_left = pending.ticks_left.checked_sub(1)?;
    Some(pending)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::actions::tests::World;

    /// The inventory menu's layout: result, crafting grid, armour, main, hotbar, off hand.
    fn inventory_kinds() -> Vec<MenuSlotKind> {
        let mut kinds = vec![MenuSlotKind::Result];
        kinds.extend([MenuSlotKind::CraftingGrid; 4]);
        kinds.extend((36..40).rev().map(MenuSlotKind::Player));
        kinds.extend((9..36).map(MenuSlotKind::Player));
        kinds.extend((0..9).map(MenuSlotKind::Player));
        kinds.push(MenuSlotKind::Player(40));
        kinds
    }

    #[test]
    fn main_inventory_first_then_hotbar_never_armour_or_off_hand() {
        let slots = inventory_slots(&inventory_kinds());
        assert_eq!(slots.len(), 36);
        assert_eq!(slots[0], (9, 9));
        assert_eq!(slots[26], (35, 35));
        assert_eq!(slots[27], (36, 0));
        assert_eq!(slots[35], (44, 8));
    }

    #[test]
    fn free_and_park_slots() {
        let world = World::new();
        let kinds = inventory_kinds();
        let mut slots: Vec<Option<ItemStack>> = vec![None; kinds.len()];
        // the crafting grid and armour do not count
        assert_eq!(free_slot(&kinds, &slots), Some((9, 9)));
        for slot in &mut slots[9..45] {
            *slot = Some(world.stack("oak_planks", 64));
        }
        assert_eq!(free_slot(&kinds, &slots), None);
        let dirt = world.stack("dirt", 10);
        assert_eq!(park_slot(&kinds, &slots, &dirt, 64), None);
        // the same item with room for the whole cursor stack
        slots[30] = Some(world.stack("dirt", 55));
        assert_eq!(park_slot(&kinds, &slots, &dirt, 64), None);
        slots[38] = Some(world.stack("dirt", 54));
        assert_eq!(park_slot(&kinds, &slots, &dirt, 64), Some((38, 2)));
        // an empty slot wins
        slots[40] = None;
        assert_eq!(park_slot(&kinds, &slots, &dirt, 64), Some((40, 4)));
    }

    #[test]
    fn a_chest_menu_uses_its_player_slots() {
        let mut kinds = vec![MenuSlotKind::Storage; 27];
        kinds.extend((9..36).map(MenuSlotKind::Player));
        kinds.extend((0..9).map(MenuSlotKind::Player));
        let slots = vec![None; kinds.len()];
        assert_eq!(free_slot(&kinds, &slots), Some((27, 9)));
        assert_eq!(free_slot(&[MenuSlotKind::Other; 46], &slots), None);
    }

    #[test]
    fn resync_needs_any_empty_slot() {
        let world = World::new();
        let mut slots = vec![Some(world.stack("dirt", 1)); 46];
        assert_eq!(empty_slot(&slots), None);
        slots[3] = None;
        assert_eq!(empty_slot(&slots), Some(3));
    }
}
