//! Brings the client's cursor in line after the server wrote it.
//!
//! Take onto the cursor and store from it work as in the Java mod: the server writes the cursor
//! (`ItemPlace::PlayerCursor`). But Horizon never sends `SetCursorItem` for a mod's write to the
//! cursor alone (a slot's write goes out with the menu's slot sync, the cursor's does not), so
//! the client would keep a ghost: the stored stack still on its cursor, or a taken one missing.
//!
//! So right after such a request the client sends one vanilla click that changes nothing on
//! either side ([`noop_click`]). The server runs it after the request (same connection, in
//! order) and answers every click whose cursor differs from its own with `SetCursorItem`
//! (`answer_click`, as vanilla's `handleContainerClick`), which corrects the client's cursor
//! within one round trip. No slot ever shows anything that is not there.

use mod_api::{ClientHost, ItemStack, MenuClick, MenuRef, MenuSlotKind};

use crate::actions::INVENTORY_SLOTS;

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

/// The menu's main inventory slots as (menu slot, inventory index).
pub fn inventory_slots(kinds: &[MenuSlotKind]) -> Vec<(usize, usize)> {
    kinds
        .iter()
        .enumerate()
        .filter_map(|(menu_slot, kind)| match kind {
            MenuSlotKind::Player(i) if (*i as usize) < INVENTORY_SLOTS => {
                Some((menu_slot, *i as usize))
            }
            _ => None,
        })
        .collect()
}

/// A click that changes nothing, whatever the cursor holds on either side:
/// - a Shift-click on an empty slot moves nothing (`quickMoveStack` of an empty slot);
/// - else (every slot full) a double-click on a full main inventory slot: `PICKUP_ALL` collects
///   only while the clicked slot is empty or cannot be picked up from, and a main inventory slot
///   always can (unlike armour with Curse of Binding).
///
/// `Clone` would need no free slot, but the client refuses it outside creative mode.
pub fn noop_click(kinds: &[MenuSlotKind], slots: &[Option<ItemStack>]) -> Option<MenuClick> {
    let inventory = inventory_slots(kinds);
    let empty = inventory
        .iter()
        .map(|&(menu_slot, _)| menu_slot)
        .chain(0..slots.len())
        .find(|&slot| matches!(slots.get(slot), Some(None)));
    if let Some(slot) = empty {
        return Some(MenuClick::QuickMove { slot });
    }
    inventory
        .into_iter()
        .find(|&(menu_slot, _)| matches!(slots.get(menu_slot), Some(Some(_))))
        .map(|(slot, _)| MenuClick::PickupAll { slot })
}

/// Sends [`noop_click`]: the server's answer brings the client's cursor in line with the
/// server's. Returns whether it went out (not in menus the API gives no handle for, where the
/// server cannot write the cursor either).
pub fn resync_cursor(host: &mut dyn ClientHost) -> bool {
    let Some((menu, kinds, slots)) = read_menu(host) else {
        return false;
    };
    let Some(click) = noop_click(&kinds, &slots) else {
        return false;
    };
    menu.click(host, &[click])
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
    fn main_inventory_and_hotbar_never_armour_or_off_hand() {
        let slots = inventory_slots(&inventory_kinds());
        assert_eq!(slots.len(), 36);
        assert_eq!(slots[0], (9, 9));
        assert_eq!(slots[35], (44, 8));
    }

    #[test]
    fn the_noop_click_is_a_shift_click_on_an_empty_slot() {
        let world = World::new();
        let kinds = inventory_kinds();
        let mut slots = vec![Some(world.stack("dirt", 1)); kinds.len()];
        slots[3] = None;
        assert_eq!(
            noop_click(&kinds, &slots),
            Some(MenuClick::QuickMove { slot: 3 })
        );
        // an empty main inventory slot first
        slots[40] = None;
        assert_eq!(
            noop_click(&kinds, &slots),
            Some(MenuClick::QuickMove { slot: 40 })
        );
    }

    #[test]
    fn a_full_menu_gets_a_double_click_on_a_full_inventory_slot() {
        let world = World::new();
        let kinds = inventory_kinds();
        let slots = vec![Some(world.stack("dirt", 1)); kinds.len()];
        // never the result, the crafting grid or armour
        assert_eq!(
            noop_click(&kinds, &slots),
            Some(MenuClick::PickupAll { slot: 9 })
        );
        let chest = vec![MenuSlotKind::Storage; 27];
        assert_eq!(
            noop_click(&chest, &vec![Some(world.stack("dirt", 1)); 27]),
            None
        );
    }
}
