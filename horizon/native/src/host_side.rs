//! [`PlayerSide`] on the real server: the player's open menu, cursor and inventory through the
//! mod API's item places, each write in its own transaction.

use mod_api::{
    ENTITY_ITEMS, Hand, Host, HostTransaction, ItemPlace, ItemResource, ItemStack, MenuRef,
    MenuSlotBacking, PlayerRef, ServerHost,
};

use crate::actions::PlayerSide;
use crate::items::{HostFacts, ItemFacts, PocketKey};

/// `Inventory` numbers of the main inventory and the off hand, which pickups use.
const MAIN_AND_OFF_HAND: [usize; 37] = {
    let mut slots = [0usize; 37];
    let mut i = 0;
    while i < 36 {
        slots[i] = i;
        i += 1;
    }
    slots[36] = 40;
    slots
};

pub struct HostPlayer<'a> {
    pub host: &'a mut dyn ServerHost,
    pub player: PlayerRef,
}

impl<'a> HostPlayer<'a> {
    pub fn new(host: &'a mut dyn ServerHost, player: PlayerRef) -> Self {
        Self { host, player }
    }

    fn read(&self) -> &dyn Host {
        &*self.host
    }

    /// The open menu, or the inventory menu. None where the API gives no menu (crafting tables,
    /// merchants and other workstations).
    fn menu(&self) -> Option<MenuRef> {
        self.player.container_menu(self.read())
    }

    /// Main inventory slot `index` as a place: it does not need a menu handle, so it also works
    /// in workstations, and its writes reach the client with the open menu's slot sync.
    fn inventory_place(&self, index: usize) -> Option<ItemPlace> {
        (index < crate::actions::INVENTORY_SLOTS).then(|| ItemPlace::PlayerSlot {
            player: self.player.uuid(),
            slot: index as i32,
        })
    }

    fn moved(&mut self, place: ItemPlace, resource: &ItemResource, n: u32, insert: bool) -> u32 {
        if n == 0 {
            return 0;
        }
        self.host
            .transaction(|host, tx| {
                Ok::<u32, ()>(if insert {
                    place.insert(host, tx, resource, n)
                } else {
                    place.extract(host, tx, resource, n)
                })
            })
            .unwrap_or(0)
    }
}

impl ItemFacts for HostPlayer<'_> {
    fn id(&self, stack: &ItemStack) -> String {
        HostFacts(self.read()).id(stack)
    }
    fn max_stack(&self, stack: &ItemStack) -> u32 {
        HostFacts(self.read()).max_stack(stack)
    }
    fn in_tag(&self, stack: &ItemStack, tag: &str) -> bool {
        HostFacts(self.read()).in_tag(stack, tag)
    }
}

impl PlayerSide for HostPlayer<'_> {
    fn facts(&self) -> &dyn ItemFacts {
        self
    }

    fn carried(&mut self) -> Option<ItemStack> {
        let menu = self.menu()?;
        menu.carried(self.read()).flatten()
    }

    fn give_carried(&mut self, key: &PocketKey, n: u32) -> u32 {
        let Some(menu) = self.menu() else {
            return 0;
        };
        self.moved(menu.cursor(), &ItemResource::of(key.stack()), n, true)
    }

    fn take_carried(&mut self, n: u32) -> u32 {
        let (Some(menu), Some(carried)) = (self.menu(), self.carried()) else {
            return 0;
        };
        self.moved(menu.cursor(), &ItemResource::of(&carried), n, false)
    }

    fn slot_count(&mut self) -> usize {
        self.menu()
            .and_then(|m| m.slot_count(self.read()))
            .unwrap_or(0)
    }

    fn slot(&mut self, index: usize) -> Option<ItemStack> {
        self.menu()?.slot(self.read(), index).flatten()
    }

    fn slot_storable(&mut self, index: usize) -> bool {
        let Some(menu) = self.menu() else {
            return false;
        };
        let host = self.read();
        let Some(stack) = menu.slot(host, index).flatten() else {
            return false;
        };
        // mayPickup, and not a result slot: the crafting result, or a slot that takes nothing
        // in (furnace, merchant, anvil… results; vanilla's result slots refuse mayPlace)
        menu.slot_gives(host, index) == Some(true)
            && menu.slot_backing(host, index) != Some(MenuSlotBacking::CraftResult)
            && menu.slot_holds(host, index, &stack).is_some_and(|n| n > 0)
    }

    fn take_slot(&mut self, index: usize, n: u32) -> u32 {
        let (Some(menu), Some(stack)) = (self.menu(), self.slot(index)) else {
            return 0;
        };
        let place = ItemPlace::MenuSlot { menu, slot: index };
        self.moved(place, &ItemResource::of(&stack), n, false)
    }

    fn add_to_inventory(&mut self, key: &PocketKey, n: u32) -> u32 {
        let entity = self.player.entity();
        let Some(items) = entity.capability(self.host, &ENTITY_ITEMS, ()) else {
            return 0;
        };
        let resource = ItemResource::of(key.stack());
        self.host
            .transaction(|host, tx| Ok::<u32, ()>(items.insert_any(host, tx, &resource, n)))
            .unwrap_or(0)
    }

    fn inventory_room(&mut self, key: &PocketKey, n: u32) -> u32 {
        let entity = self.player.entity();
        let Some(items) = entity.capability(self.host, &ENTITY_ITEMS, ()) else {
            return 0;
        };
        let resource = ItemResource::of(key.stack());
        // a transaction that aborts: nothing changes
        match self
            .host
            .transaction(|host, tx| Err::<(), u32>(items.insert_any(host, tx, &resource, n)))
        {
            Err(room) => room,
            Ok(()) => 0,
        }
    }

    fn take_from_inventory(&mut self, key: &PocketKey, n: u32) -> u32 {
        let entity = self.player.entity();
        let Some(items) = entity.capability(self.host, &ENTITY_ITEMS, ()) else {
            return 0;
        };
        let resource = ItemResource::of(key.stack());
        self.host
            .transaction(|host, tx| {
                let mut took = 0;
                for index in MAIN_AND_OFF_HAND {
                    if took >= n {
                        break;
                    }
                    took += items.extract(host, tx, index, &resource, n - took);
                }
                Ok::<u32, ()>(took)
            })
            .unwrap_or(0)
    }

    fn main_hand(&mut self) -> Option<ItemStack> {
        let place = ItemPlace::PlayerHand {
            player: self.player.uuid(),
            hand: Hand::Main,
        };
        place.stack(self.host)
    }

    fn take_main_hand(&mut self, n: u32) -> u32 {
        let Some(stack) = self.main_hand() else {
            return 0;
        };
        let place = ItemPlace::PlayerHand {
            player: self.player.uuid(),
            hand: Hand::Main,
        };
        self.moved(place, &ItemResource::of(&stack), n, false)
    }

    fn inventory_slot(&mut self, index: usize) -> Option<ItemStack> {
        self.inventory_place(index)?.stack(self.host)
    }

    fn take_inventory_slot(&mut self, index: usize, n: u32) -> u32 {
        let (Some(place), Some(stack)) = (self.inventory_place(index), self.inventory_slot(index))
        else {
            return 0;
        };
        self.moved(place, &ItemResource::of(&stack), n, false)
    }

    fn throw(&mut self, key: &PocketKey, n: u32) -> u32 {
        let Some(stack) = key.to_stack(n) else {
            return 0;
        };
        match self.player.drop_stack(self.host, stack, true) {
            Ok(None) => n,
            // a mod refused the toss (`item_toss`): it comes back untouched
            Ok(Some(back)) => n.saturating_sub(back.count()),
            Err(_) => 0,
        }
    }
}
