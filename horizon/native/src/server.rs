//! The server side (Java `PocketManager` plus the receivers in `BottomlessPockets`): loads,
//! caches, saves and syncs the infinite inventories, one file per player and world, and runs the
//! clients' requests and the pickup hooks.

use std::collections::{HashMap, HashSet};
use std::sync::{LazyLock, Mutex, MutexGuard, OnceLock};

use mod_api::{
    Compound, ConfigFiles, ConfigPath, Host, HostTransaction, ItemStack, PlayerRef, ServerHost,
    Text, ToClient,
};

use crate::actions::{self, PlayerSide};
use crate::config_store;
use crate::host_side::HostPlayer;
use crate::items::{HostFacts, PocketKey};
use crate::nbt_file;
use crate::net::{
    self, Action, ActionRequest, Entry, Notice, RuleOp, RuleRequest, StackBytes, ViewRequest,
};
use crate::pocket_data::PocketData;
use crate::rule::{Rule, RuleMode};

/// Every 60 s, as the Java mod.
pub const SAVE_INTERVAL_TICKS: u64 = 20 * 60;
/// How often an open admin inventory view is refreshed.
const VIEW_REFRESH_TICKS: u64 = 10;

/// Where the files are: `<world>/data/bottomless_pockets/<uuid>.dat` like the Java mod (native),
/// or the save's mod data folder (wasm, which has no file system).
pub trait SaveStore {
    fn read(&self, uuid: u128) -> Result<Option<Vec<u8>>, String>;
    fn write(&self, uuid: u128, bytes: &[u8]) -> Result<(), String>;
    /// Keeps a copy of a file that could not be read.
    fn keep_broken(&self, uuid: u128, bytes: &[u8]);
}

/// The loaded inventories and who needs a sync.
#[derive(Default)]
pub struct Pockets {
    cache: HashMap<u128, PocketData>,
    needs_sync: HashSet<u128>,
    ticks: u64,
    views: Vec<AdminView>,
}

/// An OP looking at another player's inventory (`/bottomlesspockets inventory <player>`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AdminView {
    pub admin: u128,
    pub window: i32,
    pub target: u128,
}

impl Pockets {
    /// The player's data, loaded on first use (also for offline players).
    pub fn get(
        &mut self,
        uuid: u128,
        store: &dyn SaveStore,
        decode: &dyn Fn(&Compound) -> Option<ItemStack>,
    ) -> &mut PocketData {
        self.cache
            .entry(uuid)
            .or_insert_with(|| load(uuid, store, decode))
    }

    pub fn mark_sync(&mut self, uuid: u128) {
        self.needs_sync.insert(uuid);
    }

    /// Saves one player's data if it changed.
    pub fn save(
        &mut self,
        uuid: u128,
        store: &dyn SaveStore,
        encode: &dyn Fn(&ItemStack) -> Option<Compound>,
    ) {
        let Some(data) = self.cache.get_mut(&uuid) else {
            return;
        };
        if !data.is_dirty() {
            return;
        }
        match nbt_file::write(&data.save(encode)).and_then(|bytes| store.write(uuid, &bytes)) {
            Ok(()) => data.clear_dirty(),
            Err(e) => eprintln!(
                "[bottomless_pockets] could not save {}: {e}",
                uuid_string(uuid)
            ),
        }
    }

    pub fn save_all(
        &mut self,
        store: &dyn SaveStore,
        encode: &dyn Fn(&ItemStack) -> Option<Compound>,
    ) {
        let ids: Vec<u128> = self.cache.keys().copied().collect();
        for id in ids {
            self.save(id, store, encode);
        }
    }

    /// Saves and forgets a player (disconnect).
    pub fn unload(
        &mut self,
        uuid: u128,
        store: &dyn SaveStore,
        encode: &dyn Fn(&ItemStack) -> Option<Compound>,
    ) {
        self.save(uuid, store, encode);
        self.cache.remove(&uuid);
        self.needs_sync.remove(&uuid);
    }

    pub fn clear(&mut self) {
        self.cache.clear();
        self.needs_sync.clear();
        self.views.clear();
    }

    pub fn is_loaded(&self, uuid: u128) -> bool {
        self.cache.contains_key(&uuid)
    }
}

fn load(
    uuid: u128,
    store: &dyn SaveStore,
    decode: &dyn Fn(&Compound) -> Option<ItemStack>,
) -> PocketData {
    let c = config_store::get();
    match store.read(uuid) {
        Ok(Some(bytes)) => match nbt_file::read(&bytes) {
            Ok(root) => {
                return PocketData::load(&root, decode, c.limit_per_item(), c.limit_total());
            }
            Err(e) => {
                eprintln!(
                    "[bottomless_pockets] could not read {}.dat, keeping a copy and starting empty: {e}",
                    uuid_string(uuid)
                );
                store.keep_broken(uuid, &bytes);
            }
        },
        Ok(None) => {}
        Err(e) => eprintln!(
            "[bottomless_pockets] could not read {}.dat: {e}",
            uuid_string(uuid)
        ),
    }
    PocketData::new(c.limit_per_item(), c.limit_total())
}

/// Java's `UUID.toString()`.
pub fn uuid_string(uuid: u128) -> String {
    let h = format!("{uuid:032x}");
    format!(
        "{}-{}-{}-{}-{}",
        &h[0..8],
        &h[8..12],
        &h[12..16],
        &h[16..20],
        &h[20..32]
    )
}

// ---- the files ------------------------------------------------------------------------------

/// The real save files of the open world.
pub struct WorldStore<'a>(pub &'a dyn ServerHost);

fn file_name(uuid: u128) -> String {
    format!("{}.dat", uuid_string(uuid))
}

impl WorldStore<'_> {
    fn data_files(&self) -> &dyn ConfigFiles {
        self.0.world_data_files()
    }

    fn data_read(&self, name: &str) -> Result<Option<Vec<u8>>, String> {
        let path = ConfigPath::new(name).map_err(|e| format!("{e:?}"))?;
        match self.data_files().stat(&path) {
            Ok(None) => Ok(None),
            Ok(Some(_)) => self
                .data_files()
                .read(&path)
                .map(Some)
                .map_err(|e| format!("{e:?}")),
            Err(e) => Err(format!("{e:?}")),
        }
    }

    #[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
    fn data_write(&self, name: &str, bytes: &[u8]) -> Result<(), String> {
        let path = ConfigPath::new(name).map_err(|e| format!("{e:?}"))?;
        self.data_files()
            .write(&path, bytes)
            .map_err(|e| format!("{e:?}"))
    }

    /// `<world>/data/bottomless_pockets/`, the Java mod's folder.
    #[cfg(not(target_arch = "wasm32"))]
    fn java_dir(&self) -> Option<std::path::PathBuf> {
        Some(self.0.world_dir()?.join("data").join(crate::MOD_ID))
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl SaveStore for WorldStore<'_> {
    fn read(&self, uuid: u128) -> Result<Option<Vec<u8>>, String> {
        if let Some(dir) = self.java_dir() {
            match std::fs::read(dir.join(file_name(uuid))) {
                Ok(bytes) => return Ok(Some(bytes)),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                Err(e) => return Err(e.to_string()),
            }
        }
        // a world played with the wasm build before
        self.data_read(&file_name(uuid))
    }

    fn write(&self, uuid: u128, bytes: &[u8]) -> Result<(), String> {
        let dir = self.java_dir().ok_or("no world is open")?;
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let tmp = dir.join(format!("{}.dat.tmp", uuid_string(uuid)));
        std::fs::write(&tmp, bytes).map_err(|e| e.to_string())?;
        std::fs::rename(&tmp, dir.join(file_name(uuid))).map_err(|e| e.to_string())
    }

    fn keep_broken(&self, uuid: u128, bytes: &[u8]) {
        if let Some(dir) = self.java_dir() {
            let name = format!("{}.broken-{}.dat", uuid_string(uuid), now_millis());
            let _ = std::fs::write(dir.join(name), bytes);
        }
    }
}

#[cfg(target_arch = "wasm32")]
impl SaveStore for WorldStore<'_> {
    fn read(&self, uuid: u128) -> Result<Option<Vec<u8>>, String> {
        self.data_read(&file_name(uuid))
    }

    fn write(&self, uuid: u128, bytes: &[u8]) -> Result<(), String> {
        self.data_write(&file_name(uuid), bytes)
    }

    fn keep_broken(&self, uuid: u128, bytes: &[u8]) {
        let name = format!("{}.broken-{}.dat", uuid_string(uuid), now_millis());
        let _ = self.data_write(&name, bytes);
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn now_millis() -> u128 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis())
}

#[cfg(target_arch = "wasm32")]
fn now_millis() -> u128 {
    static COUNTER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    u128::from(COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed))
}

/// The save files for `host`'s world (tests swap in memory files).
pub fn save_store(host: &dyn ServerHost) -> Box<dyn SaveStore + '_> {
    #[cfg(test)]
    if let Some(files) = test_files::current() {
        return Box::new(files);
    }
    Box::new(WorldStore(host))
}

#[cfg(test)]
pub mod test_files {
    use super::SaveStore;
    use std::cell::RefCell;
    use std::collections::HashMap;
    use std::rc::Rc;

    /// Files in memory, per test thread.
    #[derive(Clone, Default)]
    pub struct Files(pub Rc<RefCell<HashMap<u128, Vec<u8>>>>);

    thread_local! {
        static FILES: RefCell<Option<Files>> = const { RefCell::new(None) };
    }

    pub fn install() -> Files {
        let files = Files::default();
        FILES.with(|f| *f.borrow_mut() = Some(files.clone()));
        files
    }

    pub fn current() -> Option<Files> {
        FILES.with(|f| f.borrow().clone())
    }

    impl SaveStore for Files {
        fn read(&self, uuid: u128) -> Result<Option<Vec<u8>>, String> {
            Ok(self.0.borrow().get(&uuid).cloned())
        }
        fn write(&self, uuid: u128, bytes: &[u8]) -> Result<(), String> {
            self.0.borrow_mut().insert(uuid, bytes.to_vec());
            Ok(())
        }
        fn keep_broken(&self, _: u128, _: &[u8]) {}
    }
}

// ---- the global state -----------------------------------------------------------------------

static POCKETS: LazyLock<Mutex<Pockets>> = LazyLock::new(Default::default);

pub static SYNC_TX: OnceLock<ToClient<net::Sync>> = OnceLock::new();
pub static NOTICE_TX: OnceLock<ToClient<Notice>> = OnceLock::new();

/// The server's state. Held only around work on it, never across a call that fires a hook of
/// this mod.
pub fn pockets() -> MutexGuard<'static, Pockets> {
    POCKETS.lock().unwrap_or_else(|e| e.into_inner())
}

fn encoder(host: &dyn Host) -> impl Fn(&ItemStack) -> Option<Compound> + '_ {
    move |stack| stack.to_nbt(host)
}

fn decoder(host: &dyn Host) -> impl Fn(&Compound) -> Option<ItemStack> + '_ {
    move |nbt| ItemStack::from_nbt(host, nbt)
}

/// Runs `f` with the player's data (loading it first).
pub fn with_data<R>(host: &dyn ServerHost, uuid: u128, f: impl FnOnce(&mut PocketData) -> R) -> R {
    let host_ref: &dyn Host = host;
    let store = save_store(host);
    let mut p = pockets();
    let data = p.get(uuid, &*store, &decoder(host_ref));
    f(data)
}

pub fn mark_sync(uuid: u128) {
    pockets().mark_sync(uuid);
}

/// The player's data, taken out of the cache while the game is called (a call into the game may
/// run another hook of this mod), and put back afterwards.
fn with_data_out<R>(
    host: &mut dyn ServerHost,
    uuid: u128,
    f: impl FnOnce(&mut dyn ServerHost, &mut PocketData) -> R,
) -> R {
    let mut data = {
        let host_ref: &dyn Host = &*host;
        let store = save_store(&*host);
        let mut p = pockets();
        p.get(uuid, &*store, &decoder(host_ref));
        p.cache.remove(&uuid).expect("just loaded")
    };
    let result = f(host, &mut data);
    let mut p = pockets();
    // keep whichever copy came first if the player was loaded again meanwhile (cannot happen on
    // one server thread, but never lose the newer amounts)
    p.cache.entry(uuid).or_insert(data);
    p.mark_sync(uuid);
    result
}

// ---- hooks ----------------------------------------------------------------------------------

pub fn player_logged_in(uuid: u128) {
    mark_sync(uuid);
}

pub fn player_logged_out(host: &mut dyn ServerHost, uuid: u128) {
    let host_ref: &dyn Host = &*host;
    let store = save_store(&*host);
    let mut p = pockets();
    p.unload(uuid, &*store, &encoder(host_ref));
    p.views.retain(|v| v.admin != uuid);
}

pub fn server_stopping(host: &mut dyn ServerHost) {
    let host_ref: &dyn Host = &*host;
    let store = save_store(&*host);
    let mut p = pockets();
    p.save_all(&*store, &encoder(host_ref));
    p.clear();
}

/// End of a server tick: send the batched syncs, autosave, refresh admin views.
pub fn server_tick_end(host: &mut dyn ServerHost) {
    let (syncs, save, views) = {
        let mut p = pockets();
        p.ticks += 1;
        let ids: Vec<u128> = p.needs_sync.drain().collect();
        let save = p.ticks.is_multiple_of(SAVE_INTERVAL_TICKS);
        let views = if p.ticks.is_multiple_of(VIEW_REFRESH_TICKS) {
            p.views.clone()
        } else {
            Vec::new()
        };
        (ids, save, views)
    };
    for uuid in syncs {
        if let Some(player) = host.player(uuid) {
            send_sync(host, player);
        }
    }
    if save {
        let host_ref: &dyn Host = &*host;
        let store = save_store(&*host);
        pockets().save_all(&*store, &encoder(host_ref));
    }
    for view in views {
        refresh_view(host, view);
    }
}

/// The sync payload of a player's data.
pub fn sync_payload(host: &dyn Host, data: &PocketData) -> net::Sync {
    let storage = data.storage();
    let entries = storage
        .keys()
        .iter()
        .filter_map(|key| {
            Some(Entry {
                stack: StackBytes::of(host, key.stack())?,
                amount: storage.amount(key),
                changed: storage.changed(key),
            })
        })
        .collect();
    net::Sync {
        entries,
        mode: data.rules().mode,
        rules: data.rules().texts(),
        auto_store: data.auto_store(),
        sort: data.sort(),
        reversed: data.reversed(),
        tab: data.tab(),
    }
}

fn send_sync(host: &mut dyn ServerHost, player: PlayerRef) {
    let Some(tx) = SYNC_TX.get() else {
        return;
    };
    let payload = {
        let host_ref: &dyn Host = &*host;
        with_data(&*host, player.uuid(), |data| sync_payload(host_ref, data))
    };
    // a client without the mod: nothing to show
    let _ = tx.send(host, player, &payload);
}

fn send_notice(host: &mut dyn ServerHost, player: PlayerRef, stack: &ItemStack, count: u32) {
    let Some(tx) = NOTICE_TX.get() else {
        return;
    };
    let host_ref: &dyn Host = &*host;
    let Some(stack) = PocketKey::of(stack)
        .to_stack(1)
        .and_then(|s| StackBytes::of(host_ref, &s))
    else {
        return;
    };
    let _ = tx.send(
        host,
        player,
        &Notice {
            stack,
            count: i64::from(count),
        },
    );
}

/// A client's [`ActionRequest`].
pub fn handle_action(host: &mut dyn ServerHost, player: PlayerRef, request: &ActionRequest) {
    let uuid = player.uuid();
    let config = config_store::get();
    let stack = {
        let host_ref: &dyn Host = &*host;
        request.key.as_ref().and_then(|k| k.stack(host_ref))
    };
    let key = stack.as_ref().map(PocketKey::of);
    // STORE_CARRIED names a main inventory slot when it is not -1 (Ctrl+click)
    let parked = usize::try_from(request.slot).ok();
    let toggled = with_data_out(host, uuid, |host, data| {
        let mut side = HostPlayer::new(host, player);
        match request.action {
            Action::TakeStack | Action::TakeHalf => {
                if let Some(key) = &key {
                    let half = request.action == Action::TakeHalf;
                    actions::take(&mut side, data, key, half);
                }
            }
            Action::TakeToInventory => {
                if let Some(key) = &key {
                    actions::take_to_inventory(&mut side, data, key);
                }
            }
            Action::StoreCarried => match (parked, &stack) {
                (Some(index), Some(stack)) => {
                    actions::store_inventory_slot(&mut side, data, &config, index, stack);
                }
                (Some(_), None) => {}
                (None, _) => {
                    actions::store_carried(&mut side, data, &config);
                }
            },
            Action::StoreSlot => {
                actions::store_slot(&mut side, data, &config, request.slot);
            }
            Action::StoreMatching => {
                let reference = key.as_ref().map(|k| k.stack().clone());
                actions::store_matching(&mut side, data, &config, request.slot, reference.as_ref());
            }
            Action::Drop => {
                if let Some(key) = &key {
                    actions::drop_stored(&mut side, data, key, i64::from(request.slot));
                }
            }
            Action::ToggleAutoStore => {
                data.set_auto_store(!data.auto_store());
                return Some(data.auto_store());
            }
        }
        None
    });
    // the Java client shows this as an overlay message when P is pressed
    if let Some(on) = toggled {
        let key = if on {
            "bottomless_pockets.auto_store_on"
        } else {
            "bottomless_pockets.auto_store_off"
        };
        let _ = player.action_bar(host, Text::translate(key, Vec::new()));
    }
}

/// A client's [`ViewRequest`].
pub fn handle_view(host: &mut dyn ServerHost, player: PlayerRef, request: &ViewRequest) {
    with_data(&*host, player.uuid(), |data| {
        data.set_view(request.sort, request.reversed, request.tab);
    });
    mark_sync(player.uuid());
}

/// A client's [`RuleRequest`].
pub fn handle_rule(host: &mut dyn ServerHost, player: PlayerRef, request: &RuleRequest) {
    with_data(&*host, player.uuid(), |data| match request.op {
        RuleOp::Add => {
            if Rule::is_valid(&request.text) {
                data.add_rule(&request.text);
            }
        }
        RuleOp::Remove => {
            data.remove_rule(&request.text);
        }
        RuleOp::Whitelist => data.set_mode(RuleMode::Whitelist),
        RuleOp::Blacklist => data.set_mode(RuleMode::Blacklist),
    });
    mark_sync(player.uuid());
}

// ---- pickups --------------------------------------------------------------------------------

/// `item_picked_up`: a touch before vanilla's `Inventory.add`. Acts only when the inventory has
/// no room at all for the stack (no later notice would fire then).
pub fn item_touched(host: &mut dyn ServerHost, uuid: u128, item: mod_api::ItemEntityRef) {
    let Some(player) = host.player(uuid) else {
        return;
    };
    let read: &dyn Host = &*host;
    // vanilla's own checks come after this hook: only a pickup that would happen counts
    let Some(stack) = item.stack(read) else {
        return;
    };
    if item.pickup_delay(read) != Some(0) || item.target(read).is_some_and(|t| t != uuid) {
        return;
    }
    if !with_data(&*host, uuid, |d| d.auto_store()) {
        return;
    }
    let key = PocketKey::of(&stack);
    let room = HostPlayer::new(host, player).inventory_room(&key, stack.count());
    if room > 0 {
        return;
    }
    let config = config_store::get();
    let out = {
        let read: &dyn Host = &*host;
        let facts = HostFacts(read);
        with_data(&*host, uuid, |data| {
            actions::pickup_without_room(&facts, data, &config, &stack)
        })
    };
    if out.stored == 0 {
        return;
    }
    if out.from_ground >= stack.count() {
        item.entity().discard(host);
    } else if let Some(rest) = stack.clone().shrink(out.from_ground) {
        let _ = item.set_stack(host, rest);
    }
    mark_sync(uuid);
    send_notice(host, player, &stack, out.stored);
}

/// `item_picked_up_post` / `item_picked_up_partial`: vanilla took `original` less `remaining`.
pub fn item_picked_up(
    host: &mut dyn ServerHost,
    uuid: u128,
    original: &ItemStack,
    remaining: &mut Option<ItemStack>,
) {
    let Some(player) = host.player(uuid) else {
        return;
    };
    let left = remaining.as_ref().map_or(0, ItemStack::count);
    let taken = original.count().saturating_sub(left);
    let config = config_store::get();
    let out = {
        let read: &dyn Host = &*host;
        let facts = HostFacts(read);
        with_data(&*host, uuid, |data| {
            actions::pickup_after_add(&facts, data, &config, original, taken, left)
        })
    };
    if out.stored == 0 {
        return;
    }
    let key = PocketKey::of(original);
    if out.from_inventory > 0 {
        let took = HostPlayer::new(host, player).take_from_inventory(&key, out.from_inventory);
        if took < out.from_inventory {
            // the inventory held fewer than expected: those were not stored after all
            with_data(&*host, uuid, |data| {
                data.storage_mut()
                    .extract(&key, i64::from(out.from_inventory - took), i32::MAX);
            });
        }
    }
    if out.from_ground > 0 {
        *remaining = remaining.take().and_then(|r| r.shrink(out.from_ground));
    }
    mark_sync(uuid);
    send_notice(host, player, original, out.stored);
}

// ---- admin views ----------------------------------------------------------------------------

/// `Inventory` index (0..41) to an item place slot number: main 0..36, armour 100..=103, off
/// hand -106.
pub fn inventory_place_slot(index: usize) -> Option<i32> {
    match index {
        0..36 => Some(index as i32),
        36..40 => Some(100 + index as i32 - 36),
        40 => Some(-106),
        _ => None,
    }
}

/// The 54 slots of the view: the target's 41 inventory slots, the rest empty.
pub fn view_items(host: &dyn Host, target: PlayerRef) -> Vec<Option<ItemStack>> {
    let mut items = vec![None; 54];
    for (index, stack) in target.inventory_slots(host).unwrap_or_default() {
        if let Some(slot) = items.get_mut(index as usize).filter(|_| index < 41) {
            *slot = Some(stack);
        }
    }
    items
}

pub fn open_view(
    host: &mut dyn ServerHost,
    admin: PlayerRef,
    target: PlayerRef,
    title: Text,
) -> bool {
    let items = view_items(&*host, target);
    match host.open_menu(
        admin.uuid(),
        6,
        title,
        items,
        mod_api::MenuReplace::CloseFirst,
    ) {
        Ok(Some(window)) => {
            pockets().views.push(AdminView {
                admin: admin.uuid(),
                window,
                target: target.uuid(),
            });
            true
        }
        _ => false,
    }
}

fn refresh_view(host: &mut dyn ServerHost, view: AdminView) {
    let Some(target) = host.player(view.target) else {
        host.close_menu(view.admin);
        pockets().views.retain(|v| *v != view);
        return;
    };
    let items = view_items(&*host, target);
    if host.menu_set_items(view.admin, view.window, items).is_err() {
        pockets().views.retain(|v| *v != view);
    }
}

pub fn menu_closed(uuid: u128, window: i32) {
    pockets()
        .views
        .retain(|v| !(v.admin == uuid && v.window == window));
}

/// A click in an admin view: a left/right click swaps the cursor with the target's slot, a
/// shift-click moves the target's stack into the admin's inventory.
pub fn menu_clicked(host: &mut dyn ServerHost, uuid: u128, window: i32, slot: i32, mode: i32) {
    let view = pockets()
        .views
        .iter()
        .copied()
        .find(|v| v.admin == uuid && v.window == window);
    let Some(view) = view else {
        return;
    };
    let (Some(admin), Some(target_slot)) = (
        host.player(uuid),
        usize::try_from(slot).ok().and_then(inventory_place_slot),
    ) else {
        return;
    };
    let Some(menu) = host.menu(uuid, window) else {
        return;
    };
    let target = mod_api::ItemPlace::PlayerSlot {
        player: view.target,
        slot: target_slot,
    };
    let there = target.stack(host);
    match mode {
        0 => {
            let cursor = menu.cursor();
            let held = cursor.stack(host);
            let _ = host.transaction(|h, tx| {
                if let Some(s) = &there {
                    let res = mod_api::ItemResource::of(s);
                    if target.extract(h, tx, &res, s.count()) != s.count() {
                        return Err(());
                    }
                }
                if let Some(s) = &held {
                    let res = mod_api::ItemResource::of(s);
                    if cursor.extract(h, tx, &res, s.count()) != s.count()
                        || target.insert(h, tx, &res, s.count()) != s.count()
                    {
                        return Err(());
                    }
                }
                if let Some(s) = &there {
                    let res = mod_api::ItemResource::of(s);
                    if cursor.insert(h, tx, &res, s.count()) != s.count() {
                        return Err(());
                    }
                }
                Ok(())
            });
        }
        1 => {
            if let Some(s) = there {
                let key = PocketKey::of(&s);
                let room = HostPlayer::new(host, admin).inventory_room(&key, s.count());
                let res = mod_api::ItemResource::of(&s);
                let moved = host
                    .transaction(|h, tx| Ok::<u32, ()>(target.extract(h, tx, &res, room)))
                    .unwrap_or(0);
                let added = HostPlayer::new(host, admin).add_to_inventory(&key, moved);
                if added < moved {
                    let _ = host.transaction(|h, tx| {
                        Ok::<u32, ()>(target.insert(h, tx, &res, moved - added))
                    });
                }
            }
        }
        _ => {}
    }
    refresh_view(host, view);
}

/// The name of a stack for chat.
pub fn item_name(host: &dyn Host, stack: &ItemStack) -> Text {
    crate::items::display_name(host, stack)
}

/// For `/pockets` commands that change another player's data and need the side.
pub fn with_side<R>(
    host: &mut dyn ServerHost,
    player: PlayerRef,
    f: impl FnOnce(&mut dyn PlayerSide, &mut PocketData) -> R,
) -> R {
    with_data_out(host, player.uuid(), |host, data| {
        let mut side = HostPlayer::new(host, player);
        f(&mut side, data)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    #[derive(Default)]
    struct MemoryStore {
        files: RefCell<HashMap<u128, Vec<u8>>>,
        broken: RefCell<Vec<u128>>,
    }

    impl SaveStore for MemoryStore {
        fn read(&self, uuid: u128) -> Result<Option<Vec<u8>>, String> {
            Ok(self.files.borrow().get(&uuid).cloned())
        }
        fn write(&self, uuid: u128, bytes: &[u8]) -> Result<(), String> {
            self.files.borrow_mut().insert(uuid, bytes.to_vec());
            Ok(())
        }
        fn keep_broken(&self, uuid: u128, _: &[u8]) {
            self.broken.borrow_mut().push(uuid);
        }
    }

    #[test]
    fn uuid_like_java() {
        assert_eq!(
            uuid_string(0x0123_4567_89ab_cdef_0123_4567_89ab_cdef),
            "01234567-89ab-cdef-0123-456789abcdef"
        );
        assert_eq!(uuid_string(1), "00000000-0000-0000-0000-000000000001");
    }

    #[test]
    fn inventory_numbers_to_places() {
        assert_eq!(inventory_place_slot(0), Some(0));
        assert_eq!(inventory_place_slot(35), Some(35));
        assert_eq!(inventory_place_slot(36), Some(100));
        assert_eq!(inventory_place_slot(39), Some(103));
        assert_eq!(inventory_place_slot(40), Some(-106));
        assert_eq!(inventory_place_slot(41), None);
    }

    #[test]
    fn save_restart_load_keeps_settings_and_only_saves_when_dirty() {
        let store = MemoryStore::default();
        let encode = |_: &ItemStack| -> Option<Compound> { None };
        let decode = |_: &Compound| -> Option<ItemStack> { None };
        let mut p = Pockets::default();
        let data = p.get(7, &store, &decode);
        data.add_rule("#planks");
        data.set_auto_store(false);
        p.unload(7, &store, &encode);
        assert!(store.files.borrow().contains_key(&7));
        assert!(!p.is_loaded(7));
        let data = p.get(7, &store, &decode);
        assert_eq!(data.rules().texts(), ["#planks"]);
        assert!(!data.auto_store());
        assert!(!data.is_dirty());
        store.files.borrow_mut().clear();
        p.save_all(&store, &encode);
        assert!(
            store.files.borrow().is_empty(),
            "nothing changed, nothing written"
        );
    }

    #[test]
    fn broken_file_is_kept_and_replaced_by_an_empty_inventory() {
        let store = MemoryStore::default();
        store.files.borrow_mut().insert(3, b"garbage".to_vec());
        let decode = |_: &Compound| -> Option<ItemStack> { None };
        let mut p = Pockets::default();
        assert!(p.get(3, &store, &decode).storage().is_empty());
        assert_eq!(*store.broken.borrow(), [3]);
    }
}
