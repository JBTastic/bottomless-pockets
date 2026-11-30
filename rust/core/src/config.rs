//! Mod configuration (spec/config.json). Server: limits, blacklist (rules; matching items are
//! never stored), what happens when the inventory is full. Client: sidebar and notices.

use crate::error::InvalidArgument;
use crate::layout::Side;
use crate::rule::{Rule, RuleList, RuleMode};

/// Modifier key that stores items with a click.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StoreModifier {
    Ctrl,
    Alt,
    Shift,
}

impl StoreModifier {
    pub const VALUES: [StoreModifier; 3] = [
        StoreModifier::Ctrl,
        StoreModifier::Alt,
        StoreModifier::Shift,
    ];

    /// The Java constant name, e.g. `CTRL`.
    pub fn name(self) -> &'static str {
        match self {
            StoreModifier::Ctrl => "CTRL",
            StoreModifier::Alt => "ALT",
            StoreModifier::Shift => "SHIFT",
        }
    }

    /// Like Java's `valueOf`: the exact constant name.
    pub fn from_name(name: &str) -> Option<Self> {
        Self::VALUES.into_iter().find(|v| v.name() == name)
    }
}

/// Validated configuration: limits `>= 0`, every blacklist entry is a valid rule.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct PocketsConfig {
    limit_per_item: i64,
    limit_total: i64,
    blacklist: Vec<String>,
    store_everything_when_full: bool,
    sidebar_enabled: bool,
    sidebar_side: Side,
    show_notices: bool,
    store_modifier: StoreModifier,
    excluded_screens: Vec<String>,
}

impl Default for PocketsConfig {
    fn default() -> Self {
        Self::DEFAULT
    }
}

impl PocketsConfig {
    pub const DEFAULT: PocketsConfig = PocketsConfig {
        limit_per_item: 0,
        limit_total: 0,
        blacklist: Vec::new(),
        store_everything_when_full: true,
        sidebar_enabled: true,
        sidebar_side: Side::Right,
        show_notices: true,
        store_modifier: StoreModifier::Ctrl,
        excluded_screens: Vec::new(),
    };

    #[allow(clippy::too_many_arguments)]
    pub fn new(
        limit_per_item: i64,
        limit_total: i64,
        blacklist: Vec<String>,
        store_everything_when_full: bool,
        sidebar_enabled: bool,
        sidebar_side: Side,
        show_notices: bool,
        store_modifier: StoreModifier,
        excluded_screens: Vec<String>,
    ) -> Result<Self, InvalidArgument> {
        if limit_per_item < 0 || limit_total < 0 {
            return Err(InvalidArgument::new("limits must be >= 0"));
        }
        for rule in &blacklist {
            Rule::parse(rule)?;
        }
        Ok(Self {
            limit_per_item,
            limit_total,
            blacklist,
            store_everything_when_full,
            sidebar_enabled,
            sidebar_side,
            show_notices,
            store_modifier,
            excluded_screens,
        })
    }

    pub fn limit_per_item(&self) -> i64 {
        self.limit_per_item
    }

    pub fn limit_total(&self) -> i64 {
        self.limit_total
    }

    pub fn blacklist(&self) -> &[String] {
        &self.blacklist
    }

    pub fn store_everything_when_full(&self) -> bool {
        self.store_everything_when_full
    }

    pub fn sidebar_enabled(&self) -> bool {
        self.sidebar_enabled
    }

    pub fn sidebar_side(&self) -> Side {
        self.sidebar_side
    }

    pub fn show_notices(&self) -> bool {
        self.show_notices
    }

    pub fn store_modifier(&self) -> StoreModifier {
        self.store_modifier
    }

    pub fn excluded_screens(&self) -> &[String] {
        &self.excluded_screens
    }

    /// Blacklist as a rule list: listed = never stored.
    pub fn blacklist_rules(&self) -> RuleList {
        RuleList::parse(RuleMode::Whitelist, &self.blacklist)
            .expect("blacklist rules are validated in the constructor")
    }
}
