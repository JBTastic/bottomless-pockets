//! The client side: what the server last said (Java `ClientPockets`), the sidebar, the notices,
//! the auto-store key. Input hooks only read the game, so requests are queued and sent on the
//! next client tick.

pub mod cursor;
pub mod geometry;
pub mod notices;
pub mod sidebar;

use std::sync::{LazyLock, Mutex, MutexGuard, OnceLock};

use mod_api::{ClientHost, Host, IPayloadContext, ItemStack, ToServer};

use crate::net::{self, Action, ActionRequest, RuleRequest, StackBytes, ViewRequest};
use crate::rule::RuleMode;
use crate::sorting::SortOrder;
use crate::tab::Tab;
use notices::Notices;
use sidebar::Sidebar;

pub const TOGGLE_KEY: &str = "toggle_auto_store";
/// Most ticks the mod's clicks wait for the answer to an action (a lost answer).
pub const ANSWER_TICKS: u32 = 20;

/// One stored item kind as the client knows it.
#[derive(Debug, Clone, PartialEq)]
pub struct ClientEntry {
    pub stack: ItemStack,
    pub amount: i64,
    pub changed: i64,
}

/// The last [`net::Sync`], with the stacks decoded.
#[derive(Debug, Clone, PartialEq)]
pub struct ClientSync {
    pub entries: Vec<ClientEntry>,
    pub mode: RuleMode,
    pub rules: Vec<String>,
    pub auto_store: bool,
    pub sort: SortOrder,
    pub reversed: bool,
    pub tab: Tab,
}

impl ClientSync {
    pub fn decode(host: &dyn Host, sync: &net::Sync) -> Self {
        Self {
            entries: sync
                .entries
                .iter()
                .filter_map(|e| {
                    Some(ClientEntry {
                        stack: e.stack.stack(host)?,
                        amount: e.amount,
                        changed: e.changed,
                    })
                })
                .collect(),
            mode: sync.mode,
            rules: sync.rules.clone(),
            auto_store: sync.auto_store,
            sort: sync.sort,
            reversed: sync.reversed,
            tab: sync.tab,
        }
    }
}

/// A request waiting for the next client tick.
#[derive(Debug, Clone, PartialEq)]
pub enum Outgoing {
    Action(ActionRequest),
    /// TAKE_STACK/TAKE_HALF of `key` onto the cursor, through a slot ([`cursor`]).
    Take {
        half: bool,
        key: ItemStack,
    },
    /// Store the cursor stack, through a slot ([`cursor`]).
    StoreCarried,
    /// STORE_MATCHING; a matching cursor stack is first put down into a slot ([`cursor`]).
    StoreMatching {
        reference: ItemStack,
        slot: i32,
    },
    View(ViewRequest),
    Rule(RuleRequest),
}

/// The client's state. One mod instance serves the window and the integrated server, so this
/// is apart from the server's.
#[derive(Default)]
pub struct Client {
    pub sync: Option<ClientSync>,
    /// Bumped on each sync, for the sidebar's caches.
    pub version: u64,
    pub outbox: Vec<Outgoing>,
    pub notices: Notices,
    pub sidebar: Option<Sidebar>,
    /// Kept while the game runs, so the sidebar looks the same on the next screen.
    pub query: String,
    pub collapsed: bool,
    /// Last modifier+click on a slot: time, slot, item (for the double click).
    pub last_store: Option<(u64, usize, ItemStack)>,
    /// A take into a slot waiting to be clicked onto the cursor.
    pub pickup: Option<cursor::PendingPickup>,
    /// The sync version when the last action went out, and the ticks since (see
    /// [`Client::waiting`]).
    pub awaiting: Option<(u64, u32)>,
    /// A request on the cursor itself went out: correct the client's cursor once it is answered
    /// ([`cursor::resync_cursor`]).
    pub resync: bool,
}

impl Client {
    pub fn update(&mut self, sync: ClientSync) {
        self.sync = Some(sync);
        self.version += 1;
    }

    pub fn clear(&mut self) {
        self.sync = None;
        self.version += 1;
        self.notices.clear();
        self.outbox.clear();
        self.pickup = None;
        self.awaiting = None;
        self.resync = false;
    }

    /// An action went out: the mod's own clicks wait for its answer.
    pub fn sent_action(&mut self) {
        self.awaiting = Some((self.version, 0));
    }

    /// Whether an action is still unanswered. The server answers every action with a sync at
    /// the end of the tick it ran in, after the tick's slot sync. A click that reaches the
    /// server in that same tick, after the action wrote a slot, makes Horizon take the written
    /// slot as known to the client (`answer_click` records the whole menu as sent), and the
    /// client keeps the old stack there as a ghost. So the mod clicks only once the sync came.
    pub fn waiting(&self) -> bool {
        self.awaiting.is_some()
    }

    /// Once per client tick: the wait ends with the next sync, or after [`ANSWER_TICKS`].
    pub fn wait_tick(&mut self) -> bool {
        if let Some((version, ticks)) = self.awaiting {
            self.awaiting =
                (self.version == version && ticks < ANSWER_TICKS).then_some((version, ticks + 1));
        }
        self.waiting()
    }

    pub fn send_action(
        &mut self,
        host: &dyn Host,
        action: Action,
        key: Option<&ItemStack>,
        slot: i32,
    ) {
        let key = key.and_then(|k| StackBytes::of(host, k));
        self.outbox
            .push(Outgoing::Action(ActionRequest { action, key, slot }));
    }
}

static CLIENT: LazyLock<Mutex<Client>> = LazyLock::new(Default::default);

pub fn client() -> MutexGuard<'static, Client> {
    CLIENT.lock().unwrap_or_else(|e| e.into_inner())
}

pub static ACTION_TX: OnceLock<ToServer<ActionRequest>> = OnceLock::new();
pub static VIEW_TX: OnceLock<ToServer<ViewRequest>> = OnceLock::new();
pub static RULE_TX: OnceLock<ToServer<RuleRequest>> = OnceLock::new();

/// Receives a sync (client thread).
pub fn on_sync(sync: net::Sync, cx: &mut dyn IPayloadContext) -> Result<(), String> {
    let host = cx.client_host().map_err(|e| format!("{e:?}"))?;
    let decoded = ClientSync::decode(&*host, &sync);
    client().update(decoded);
    Ok(())
}

/// Receives a notice (client thread).
pub fn on_notice(notice: net::Notice, cx: &mut dyn IPayloadContext) -> Result<(), String> {
    let host = cx.client_host().map_err(|e| format!("{e:?}"))?;
    if let Some(stack) = notice.stack.stack(&*host) {
        let now = host.millis();
        client().notices.add(stack, notice.count, now);
    }
    Ok(())
}

/// Client tick: the auto-store key, a pending pickup, then the queued requests. Clicks go out
/// before the request that relies on them, in the same tick.
pub fn tick(host: &mut dyn ClientHost) {
    while host.consume_click(crate::MOD_ID, TOGGLE_KEY) {
        client().send_action(&*host, Action::ToggleAutoStore, None, -1);
    }
    let waiting = client().wait_tick();
    // the lock is never held while the game runs a click
    let pending = client().pickup.take();
    if let Some(pending) = pending {
        let still = if waiting {
            Some(pending)
        } else {
            cursor::advance(host, pending)
        };
        client().pickup = still;
    }
    if !waiting && std::mem::take(&mut client().resync) {
        cursor::resync_cursor(host);
    }
    let mut outbox = std::mem::take(&mut client().outbox);
    let mut done = 0;
    for out in &outbox {
        let clicks = match out {
            Outgoing::Take { .. } | Outgoing::StoreCarried => true,
            Outgoing::StoreMatching { reference, .. } => cursor::carried(host)
                .is_some_and(|c| crate::items::PocketKey::of(reference).matches(&c)),
            _ => false,
        };
        if clicks && client().waiting() {
            break;
        }
        done += 1;
        let request = match out.clone() {
            Outgoing::Action(r) => r,
            Outgoing::Take { half, key } => take_request(host, half, &key),
            Outgoing::StoreCarried => match cursor::park_cursor(host) {
                Some((inv, parked)) => ActionRequest {
                    action: Action::StoreCarried,
                    key: StackBytes::of(&*host, &parked),
                    slot: inv as i32,
                },
                // no slot with room: the Java request on the cursor
                None => {
                    client().resync = true;
                    ActionRequest {
                        action: Action::StoreCarried,
                        key: None,
                        slot: -1,
                    }
                }
            },
            Outgoing::StoreMatching { reference, slot } => {
                // the server stores a cursor stack it could not be put down from
                if clicks && cursor::park_cursor(host).is_none() {
                    client().resync = true;
                }
                ActionRequest {
                    action: Action::StoreMatching,
                    key: StackBytes::of(&*host, &reference),
                    slot,
                }
            }
            Outgoing::View(r) => {
                let _ = VIEW_TX.get().map(|tx| tx.send(host, &r).map(drop));
                continue;
            }
            Outgoing::Rule(r) => {
                let _ = RULE_TX.get().map(|tx| tx.send(host, &r).map(drop));
                continue;
            }
        };
        // a server without the mod: the sidebar is hidden anyway, nothing to do
        if let Some(tx) = ACTION_TX.get() {
            let _ = tx.send(host, &request);
            client().sent_action();
        }
    }
    // what had to wait goes out first next tick
    let mut c = client();
    let newer = std::mem::take(&mut c.outbox);
    outbox.drain(..done);
    outbox.extend(newer);
    c.outbox = outbox;
}

/// A take onto the cursor: into a free inventory slot, picked up from there once it shows.
fn take_request(host: &mut dyn ClientHost, half: bool, key: &ItemStack) -> ActionRequest {
    let action = if half {
        Action::TakeHalf
    } else {
        Action::TakeStack
    };
    let slot = match cursor::plan_take(&*host, key) {
        Some((inv, pending)) => {
            client().pickup = Some(pending);
            inv as i32
        }
        // no empty slot: the Java request on the cursor
        None => {
            client().resync = true;
            -1
        }
    };
    ActionRequest {
        action,
        key: StackBytes::of(&*host, key),
        slot,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clicks_wait_for_the_answer_to_an_action() {
        let mut c = Client::default();
        assert!(!c.wait_tick());
        c.sent_action();
        assert!(c.waiting());
        assert!(c.wait_tick());
        // the server's sync answers it
        c.version += 1;
        assert!(!c.wait_tick());
        // no answer: the wait ends after ANSWER_TICKS
        c.sent_action();
        for _ in 0..ANSWER_TICKS {
            assert!(c.wait_tick());
        }
        assert!(!c.wait_tick());
        c.sent_action();
        c.clear();
        assert!(!c.waiting());
    }
}
