//! Pure logic of Bottomless Pockets, without any Minecraft dependency.
//!
//! This crate is a faithful port of the Java module `java/core`; both are tested against the
//! shared, language-independent cases in `spec/*.json`. Strings are compared case-insensitively
//! the way Java's `toLowerCase(Locale.ROOT)` does it, amounts are `i64` like Java's `long`.

pub mod amount_format;
pub mod config;
pub mod config_codec;
pub mod error;
pub mod item;
mod jstring;
pub mod layout;
pub mod rule;
pub mod search;
pub mod sorting;
pub mod storage;
pub mod tab;
pub mod wildcard;

pub use config::{PocketsConfig, StoreModifier};
pub use config_codec::ParseResult;
pub use error::{InvalidArgument, InvalidRule};
pub use item::{ItemFlag, ItemInfo};
pub use layout::{Side, SidebarLayout};
pub use rule::{Rule, RuleKind, RuleList, RuleMode};
pub use search::SearchQuery;
pub use sorting::{SortEntry, SortOrder};
pub use storage::Storage;
pub use tab::Tab;
