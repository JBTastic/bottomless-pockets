//! The client side: what the server last said (Java `ClientPockets`), the sidebar, the notices,
//! the auto-store key. Input hooks only read the game, so requests are queued and sent on the
//! next client tick.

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
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outgoing {
    Action(ActionRequest),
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

/// Client tick: the auto-store key, then the queued requests.
pub fn tick(host: &mut dyn ClientHost) {
    while host.consume_click(crate::MOD_ID, TOGGLE_KEY) {
        client().send_action(&*host, Action::ToggleAutoStore, None, -1);
    }
    let outbox = std::mem::take(&mut client().outbox);
    for out in outbox {
        // a server without the mod: the sidebar is hidden anyway, nothing to do
        let _ = match out {
            Outgoing::Action(r) => ACTION_TX.get().map(|tx| tx.send(host, &r).map(drop)),
            Outgoing::View(r) => VIEW_TX.get().map(|tx| tx.send(host, &r).map(drop)),
            Outgoing::Rule(r) => RULE_TX.get().map(|tx| tx.send(host, &r).map(drop)),
        };
    }
}
