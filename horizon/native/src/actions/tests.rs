//! The Java gametests' cases for `PocketActions`, against a fake player.

use std::collections::{HashMap, HashSet};

use mod_api::prelude::ItemsHost;
use mod_api::testing::FakeHost;
use mod_api::{Identifier, ItemKey, ItemStack};

use super::*;
use crate::config::{PocketsConfig, StoreModifier};
use crate::layout::Side;
use crate::rule::RuleMode;

/// Items: id -> (max stack, tags).
pub struct Facts {
    ids: HashMap<ItemKey, String>,
    max: HashMap<ItemKey, u32>,
    tags: HashMap<ItemKey, HashSet<String>>,
}

impl ItemFacts for Facts {
    fn id(&self, stack: &ItemStack) -> String {
        self.ids[&stack.item()].clone()
    }
    fn max_stack(&self, stack: &ItemStack) -> u32 {
        self.max[&stack.item()]
    }
    fn in_tag(&self, stack: &ItemStack, tag: &str) -> bool {
        self.tags
            .get(&stack.item())
            .is_some_and(|t| t.contains(tag))
    }
}

pub struct World {
    pub facts: Facts,
    keys: HashMap<String, ItemKey>,
}

impl World {
    pub fn new() -> Self {
        let items: [(&str, u32, &[&str]); 5] = [
            ("minecraft:dirt", 64, &[]),
            ("minecraft:oak_planks", 64, &["minecraft:planks"]),
            ("minecraft:birch_planks", 64, &["minecraft:planks"]),
            ("minecraft:ender_pearl", 16, &[]),
            ("minecraft:shulker_box", 1, &["minecraft:shulker_boxes"]),
        ];
        let mut host = FakeHost::new();
        let ids: Vec<Identifier> = items
            .iter()
            .map(|(id, _, _)| Identifier::parse(id).unwrap())
            .collect();
        host.registries.resolve_items(ids.clone()).unwrap();
        let mut facts = Facts {
            ids: HashMap::new(),
            max: HashMap::new(),
            tags: HashMap::new(),
        };
        let mut keys = HashMap::new();
        for ((id, max, tags), ident) in items.iter().zip(&ids) {
            let key = host.item_key(ident).unwrap();
            facts.ids.insert(key, id.to_string());
            facts.max.insert(key, *max);
            facts
                .tags
                .insert(key, tags.iter().map(|t| t.to_string()).collect());
            keys.insert(id.to_string(), key);
        }
        Self { facts, keys }
    }

    pub fn stack(&self, id: &str, count: u32) -> ItemStack {
        ItemStack::new(self.keys[&format!("minecraft:{id}")], count).unwrap()
    }
}

/// A player with an open menu: `slots` (with `result` slots that refuse), cursor, a 36-slot
/// inventory whose slot 0 is the main hand.
pub struct Player<'a> {
    pub world: &'a World,
    pub slots: Vec<Option<ItemStack>>,
    pub result: HashSet<usize>,
    pub carried: Option<ItemStack>,
    pub inventory: Vec<Option<ItemStack>>,
}

impl<'a> Player<'a> {
    pub fn new(world: &'a World) -> Self {
        Self {
            world,
            slots: vec![None; 10],
            result: HashSet::from([0]),
            carried: None,
            inventory: vec![None; 36],
        }
    }

    fn count(&self, id: &str) -> u32 {
        let key = PocketKey::of(&self.world.stack(id, 1));
        self.inventory
            .iter()
            .flatten()
            .filter(|s| key.matches(s))
            .map(ItemStack::count)
            .sum()
    }
}

fn shrink(slot: &mut Option<ItemStack>, n: u32) -> u32 {
    let Some(stack) = slot.take() else {
        return 0;
    };
    let n = n.min(stack.count());
    *slot = stack.shrink(n);
    n
}

impl PlayerSide for Player<'_> {
    fn facts(&self) -> &dyn ItemFacts {
        &self.world.facts
    }
    fn carried(&mut self) -> Option<ItemStack> {
        self.carried.clone()
    }
    fn give_carried(&mut self, key: &PocketKey, n: u32) -> u32 {
        match &mut self.carried {
            None => {
                self.carried = key.to_stack(n);
                n
            }
            Some(c) if key.matches(c) => {
                c.grow(n).unwrap();
                n
            }
            Some(_) => 0,
        }
    }
    fn take_carried(&mut self, n: u32) -> u32 {
        shrink(&mut self.carried, n)
    }
    fn slot_count(&mut self) -> usize {
        self.slots.len()
    }
    fn slot(&mut self, index: usize) -> Option<ItemStack> {
        self.slots[index].clone()
    }
    fn slot_storable(&mut self, index: usize) -> bool {
        self.slots[index].is_some() && !self.result.contains(&index)
    }
    fn take_slot(&mut self, index: usize, n: u32) -> u32 {
        shrink(&mut self.slots[index], n)
    }
    fn add_to_inventory(&mut self, key: &PocketKey, n: u32) -> u32 {
        let max = self.world.facts.max_stack(key.stack());
        let mut left = n;
        for slot in self.inventory.iter_mut() {
            if let Some(s) = slot
                && key.matches(s)
            {
                let room = (max - s.count()).min(left);
                s.grow(room).unwrap();
                left -= room;
            }
        }
        for slot in self.inventory.iter_mut() {
            if left > 0 && slot.is_none() {
                let put = left.min(max);
                *slot = key.to_stack(put);
                left -= put;
            }
        }
        n - left
    }
    fn inventory_room(&mut self, key: &PocketKey, n: u32) -> u32 {
        let saved = self.inventory.clone();
        let room = self.add_to_inventory(key, n);
        self.inventory = saved;
        room
    }
    fn take_from_inventory(&mut self, key: &PocketKey, n: u32) -> u32 {
        let mut took = 0;
        for slot in self.inventory.iter_mut() {
            if slot.as_ref().is_some_and(|s| key.matches(s)) {
                took += shrink(slot, n - took);
            }
        }
        took
    }
    fn main_hand(&mut self) -> Option<ItemStack> {
        self.inventory[0].clone()
    }
    fn take_main_hand(&mut self, n: u32) -> u32 {
        shrink(&mut self.inventory[0], n)
    }
    fn inventory_slot(&mut self, index: usize) -> Option<ItemStack> {
        self.inventory.get(index).cloned().flatten()
    }
    fn give_inventory_slot(&mut self, index: usize, key: &PocketKey, n: u32) -> u32 {
        let max = self.world.facts.max_stack(key.stack());
        match &mut self.inventory[index] {
            slot @ None => {
                let n = n.min(max);
                *slot = key.to_stack(n);
                n
            }
            Some(s) if key.matches(s) => {
                let n = n.min(max - s.count());
                s.grow(n).unwrap();
                n
            }
            Some(_) => 0,
        }
    }
    fn take_inventory_slot(&mut self, index: usize, n: u32) -> u32 {
        shrink(&mut self.inventory[index], n)
    }
}

fn config(limit_per_item: i64, blacklist: &[&str], full: bool) -> PocketsConfig {
    PocketsConfig::new(
        limit_per_item,
        0,
        blacklist.iter().map(|s| s.to_string()).collect(),
        full,
        true,
        Side::Right,
        true,
        StoreModifier::Ctrl,
        Vec::new(),
    )
    .unwrap()
}

fn amount(world: &World, data: &PocketData, id: &str) -> i64 {
    data.storage().amount(&PocketKey::of(&world.stack(id, 1)))
}

#[test]
fn store_slot_and_take_back() {
    let world = World::new();
    let mut p = Player::new(&world);
    let mut data = PocketData::new(0, 0);
    let c = PocketsConfig::DEFAULT;
    p.slots[3] = Some(world.stack("dirt", 40));
    assert!(store_slot(&mut p, &mut data, &c, 3));
    assert_eq!(p.slots[3], None);
    assert_eq!(amount(&world, &data, "dirt"), 40);

    let key = PocketKey::of(&world.stack("dirt", 1));
    assert!(take(&mut p, &mut data, &key, false));
    assert_eq!(p.carried.as_ref().map(ItemStack::count), Some(40));
    assert_eq!(amount(&world, &data, "dirt"), 0);
}

#[test]
fn never_stores_from_result_slots_or_out_of_range() {
    let world = World::new();
    let mut p = Player::new(&world);
    let mut data = PocketData::new(0, 0);
    let c = PocketsConfig::DEFAULT;
    p.slots[0] = Some(world.stack("oak_planks", 4));
    assert!(!store_slot(&mut p, &mut data, &c, 0));
    assert!(!store_slot(&mut p, &mut data, &c, -1));
    assert!(!store_slot(&mut p, &mut data, &c, 99));
    assert_eq!(p.slots[0].as_ref().map(ItemStack::count), Some(4));
    assert!(data.storage().is_empty());
}

#[test]
fn take_respects_max_stack_half_and_cursor() {
    let world = World::new();
    let mut p = Player::new(&world);
    let mut data = PocketData::new(0, 0);
    let pearl = PocketKey::of(&world.stack("ender_pearl", 1));
    data.storage_mut().insert(pearl.clone(), 100);
    assert!(take(&mut p, &mut data, &pearl, true));
    assert_eq!(p.carried.as_ref().map(ItemStack::count), Some(8));
    assert!(take(&mut p, &mut data, &pearl, false));
    assert_eq!(p.carried.as_ref().map(ItemStack::count), Some(16));
    assert_eq!(data.storage().amount(&pearl), 84);
    // a full cursor takes nothing, another item on the cursor blocks the take
    assert!(!take(&mut p, &mut data, &pearl, false));
    p.carried = Some(world.stack("dirt", 1));
    assert!(!take(&mut p, &mut data, &pearl, false));
    assert_eq!(data.storage().amount(&pearl), 84);
}

#[test]
fn take_to_inventory_returns_what_does_not_fit() {
    let world = World::new();
    let mut p = Player::new(&world);
    let mut data = PocketData::new(0, 0);
    for slot in p.inventory.iter_mut().skip(1) {
        *slot = Some(world.stack("oak_planks", 64));
    }
    p.inventory[0] = Some(world.stack("dirt", 60));
    let dirt = PocketKey::of(&world.stack("dirt", 1));
    data.storage_mut().insert(dirt.clone(), 100);
    assert!(take_to_inventory(&mut p, &mut data, &dirt));
    assert_eq!(p.count("dirt"), 64);
    assert_eq!(data.storage().amount(&dirt), 96);
}

#[test]
fn store_carried_and_blacklist() {
    let world = World::new();
    let mut p = Player::new(&world);
    let mut data = PocketData::new(0, 0);
    let c = config(0, &["#shulker_boxes"], true);
    p.carried = Some(world.stack("shulker_box", 1));
    assert_eq!(store_carried(&mut p, &mut data, &c), 0);
    assert!(p.carried.is_some());
    p.carried = Some(world.stack("oak_planks", 10));
    assert_eq!(store_carried(&mut p, &mut data, &c), 10);
    assert_eq!(p.carried, None);
}

#[test]
fn limits_cap_storing() {
    let world = World::new();
    let mut p = Player::new(&world);
    let c = config(50, &[], true);
    let mut data = PocketData::new(c.limit_per_item(), c.limit_total());
    p.slots[1] = Some(world.stack("dirt", 64));
    assert!(store_slot(&mut p, &mut data, &c, 1));
    assert_eq!(amount(&world, &data, "dirt"), 50);
    assert_eq!(p.slots[1].as_ref().map(ItemStack::count), Some(14));
}

#[test]
fn store_matching_takes_every_stack_of_the_kind() {
    let world = World::new();
    let mut p = Player::new(&world);
    let mut data = PocketData::new(0, 0);
    let c = PocketsConfig::DEFAULT;
    p.slots[2] = Some(world.stack("oak_planks", 10));
    p.slots[5] = Some(world.stack("oak_planks", 20));
    p.slots[6] = Some(world.stack("birch_planks", 7));
    p.carried = Some(world.stack("oak_planks", 3));
    // the first click already stored slot 2: the reference comes from the request
    let reference = world.stack("oak_planks", 1);
    p.slots[2] = None;
    assert!(store_matching(&mut p, &mut data, &c, 2, Some(&reference)));
    assert_eq!(amount(&world, &data, "oak_planks"), 23);
    assert_eq!(p.slots[6].as_ref().map(ItemStack::count), Some(7));
    assert_eq!(p.carried, None);
}

#[test]
fn store_hand() {
    let world = World::new();
    let mut p = Player::new(&world);
    let mut data = PocketData::new(0, 0);
    p.inventory[0] = Some(world.stack("dirt", 12));
    assert_eq!(
        super::store_hand(&mut p, &mut data, &PocketsConfig::DEFAULT),
        12
    );
    assert_eq!(p.inventory[0], None);
}

#[test]
fn auto_store_by_rules_or_when_full() {
    let world = World::new();
    let mut data = PocketData::new(0, 0);
    let c = PocketsConfig::DEFAULT;
    let planks = world.stack("oak_planks", 5);
    let dirt = world.stack("dirt", 5);
    assert_eq!(
        auto_store(&world.facts, &mut data, &c, &planks, 5, false),
        0
    );
    data.add_rule("#planks");
    assert_eq!(
        auto_store(&world.facts, &mut data, &c, &planks, 5, false),
        5
    );
    assert_eq!(auto_store(&world.facts, &mut data, &c, &dirt, 5, false), 0);
    assert_eq!(auto_store(&world.facts, &mut data, &c, &dirt, 5, true), 5);
    let not_full = config(0, &[], false);
    assert_eq!(
        auto_store(&world.facts, &mut data, &not_full, &dirt, 5, true),
        0
    );
    // exceptions and the blacklist mode
    data.add_rule("!oak_planks");
    assert_eq!(
        auto_store(&world.facts, &mut data, &c, &planks, 5, false),
        0
    );
    data.set_mode(RuleMode::Blacklist);
    assert_eq!(
        auto_store(&world.facts, &mut data, &c, &planks, 5, false),
        5
    );
    data.set_auto_store(false);
    assert_eq!(auto_store(&world.facts, &mut data, &c, &dirt, 5, true), 0);
}

#[test]
fn pickup_paths_match_the_java_mixin() {
    let world = World::new();
    let c = PocketsConfig::DEFAULT;
    // rules select planks: the part vanilla put into the inventory comes back out
    let mut data = PocketData::new(0, 0);
    data.add_rule("*_planks");
    let planks = world.stack("oak_planks", 10);
    let out = pickup_after_add(&world.facts, &mut data, &c, &planks, 10, 0);
    assert_eq!(
        (out.from_inventory, out.from_ground, out.stored),
        (10, 0, 10)
    );
    // partial pickup without a rule: the rest is stored because the inventory is full
    let dirt = world.stack("dirt", 10);
    let out = pickup_after_add(&world.facts, &mut data, &c, &dirt, 4, 6);
    assert_eq!((out.from_inventory, out.from_ground, out.stored), (0, 6, 6));
    // no room at all
    let out = pickup_without_room(&world.facts, &mut data, &c, &dirt);
    assert_eq!(out.stored, 10);
    let strict = config(0, &[], false);
    let out = pickup_without_room(&world.facts, &mut data, &strict, &dirt);
    assert_eq!(out.stored, 0);
    // a whole pickup that no rule selects stays in the inventory
    let out = pickup_after_add(&world.facts, &mut data, &c, &dirt, 10, 0);
    assert_eq!(out, PickupOutcome::default());
}

#[test]
fn take_into_slot_moves_what_take_would_put_on_the_cursor() {
    let world = World::new();
    let mut p = Player::new(&world);
    let mut data = PocketData::new(0, 0);
    let pearl = PocketKey::of(&world.stack("ender_pearl", 1));
    data.storage_mut().insert(pearl.clone(), 100);
    // empty cursor: a stack, or half of one
    assert!(take_into_slot(&mut p, &mut data, &pearl, false, 12));
    assert_eq!(p.inventory[12].as_ref().map(ItemStack::count), Some(16));
    assert!(take_into_slot(&mut p, &mut data, &pearl, true, 13));
    assert_eq!(p.inventory[13].as_ref().map(ItemStack::count), Some(8));
    assert_eq!(data.storage().amount(&pearl), 76);
    // the same item on the cursor: no more than it still holds (the client merges the two)
    p.carried = Some(world.stack("ender_pearl", 10));
    assert!(take_into_slot(&mut p, &mut data, &pearl, false, 14));
    assert_eq!(p.inventory[14].as_ref().map(ItemStack::count), Some(6));
    assert_eq!(data.storage().amount(&pearl), 70);
    // another item on the cursor, an occupied or invalid slot: nothing
    p.carried = Some(world.stack("dirt", 1));
    assert!(!take_into_slot(&mut p, &mut data, &pearl, false, 15));
    p.carried = None;
    assert!(!take_into_slot(&mut p, &mut data, &pearl, false, 12));
    assert!(!take_into_slot(&mut p, &mut data, &pearl, false, 36));
    assert_eq!(data.storage().amount(&pearl), 70);
    assert_eq!(p.carried, None);
}

#[test]
fn store_parked_stores_only_the_parked_count() {
    let world = World::new();
    let mut p = Player::new(&world);
    let mut data = PocketData::new(0, 0);
    let c = PocketsConfig::DEFAULT;
    // the client put 10 planks onto a slot that held 20
    p.inventory[20] = Some(world.stack("oak_planks", 30));
    let parked = world.stack("oak_planks", 10);
    assert_eq!(store_parked(&mut p, &mut data, &c, 20, &parked), 10);
    assert_eq!(p.inventory[20].as_ref().map(ItemStack::count), Some(20));
    assert_eq!(amount(&world, &data, "oak_planks"), 10);
    // another item there, an empty or invalid slot: nothing
    assert_eq!(
        store_parked(&mut p, &mut data, &c, 20, &world.stack("dirt", 5)),
        0
    );
    assert_eq!(store_parked(&mut p, &mut data, &c, 21, &parked), 0);
    assert_eq!(store_parked(&mut p, &mut data, &c, 40, &parked), 0);
    // the blacklist still applies
    let strict = config(0, &["#shulker_boxes"], true);
    p.inventory[5] = Some(world.stack("shulker_box", 1));
    assert_eq!(
        store_parked(
            &mut p,
            &mut data,
            &strict,
            5,
            &world.stack("shulker_box", 1)
        ),
        0
    );
    assert!(p.inventory[5].is_some());
}

#[test]
fn store_matching_without_a_menu_sweeps_the_inventory() {
    let world = World::new();
    let mut p = Player::new(&world);
    p.slots.clear();
    let mut data = PocketData::new(0, 0);
    let c = PocketsConfig::DEFAULT;
    p.inventory[3] = Some(world.stack("dirt", 10));
    p.inventory[30] = Some(world.stack("dirt", 5));
    p.inventory[31] = Some(world.stack("oak_planks", 5));
    assert!(!store_matching(&mut p, &mut data, &c, 3, None));
    let reference = world.stack("dirt", 1);
    assert!(store_matching(&mut p, &mut data, &c, 3, Some(&reference)));
    assert_eq!(amount(&world, &data, "dirt"), 15);
    assert_eq!(p.count("dirt"), 0);
    assert_eq!(p.count("oak_planks"), 5);
}
