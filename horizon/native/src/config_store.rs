//! The current config, `config/bottomless_pockets.json` (Java `ConfigManager`). The game writes
//! the defaults when the file is missing and reports changes (`config_reloading`), so edits apply
//! without a restart.

use std::sync::RwLock;

use mod_api::{Config, ConfigFile, ConfigKind};

use crate::config::PocketsConfig;
use crate::config_codec;

pub const FILE: &str = "bottomless_pockets.json";

static CURRENT: RwLock<Option<PocketsConfig>> = RwLock::new(None);

pub fn get() -> PocketsConfig {
    CURRENT
        .read()
        .unwrap_or_else(|e| e.into_inner())
        .clone()
        .unwrap_or(PocketsConfig::DEFAULT)
}

/// Replaces the config (tests) without touching the file.
pub fn set(config: PocketsConfig) {
    *CURRENT.write().unwrap_or_else(|e| e.into_inner()) = Some(config);
}

/// The registration: one file for both sides, defaults written when missing.
pub fn declaration() -> Config {
    Config::new(
        crate::MOD_ID,
        ConfigKind::Common,
        &config_codec::write(&PocketsConfig::DEFAULT),
    )
    .file(FILE)
}

/// `config_loading` / `config_reloading`: takes the text if it is this mod's file. Returns the
/// warnings (also printed).
pub fn load(file: &ConfigFile) -> Option<Vec<String>> {
    if file.mod_id != crate::MOD_ID || file.file != FILE {
        return None;
    }
    let result = config_codec::parse(&file.text);
    for w in &result.warnings {
        eprintln!("[bottomless_pockets] Config: {w}");
    }
    set(result.config);
    Some(result.warnings)
}
