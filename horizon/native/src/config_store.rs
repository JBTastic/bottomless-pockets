//! The current config, `config/bottomless_pockets.json` (Java `ConfigManager`). The game writes
//! the defaults when the file is missing and reports changes (`config_reloading`), so edits apply
//! without a restart; `/bottomlesspockets reload` reads the file again on demand.

use std::sync::RwLock;

use mod_api::{Config, ConfigFile, ConfigKind, ConfigPath, Host};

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
    Some(apply(&file.text))
}

/// Parses `text`, makes it the current config and returns the warnings (also printed).
fn apply(text: &str) -> Vec<String> {
    let result = config_codec::parse(text);
    for w in &result.warnings {
        eprintln!("[bottomless_pockets] Config: {w}");
    }
    set(result.config);
    result.warnings
}

/// `/bottomlesspockets reload` (Java `ConfigManager.load()`): reads `config/bottomless_pockets.json`
/// again. A missing file means the defaults (written back), an unreadable one the defaults and
/// one warning.
pub fn reload(host: &dyn Host) -> Vec<String> {
    match read_file(host) {
        Ok(Some(text)) => apply(&text),
        Ok(None) => {
            set(PocketsConfig::DEFAULT);
            write_defaults(host);
            Vec::new()
        }
        Err(e) => {
            eprintln!("[bottomless_pockets] Config not readable, using defaults: {e}");
            set(PocketsConfig::DEFAULT);
            vec![format!("not readable: {e}")]
        }
    }
}

fn read_file(host: &dyn Host) -> Result<Option<String>, String> {
    #[cfg(test)]
    if let Some(text) = test_file::current() {
        return Ok(text);
    }
    let files = host.config_files();
    let path = ConfigPath::new(FILE).map_err(|e| format!("{e:?}"))?;
    if files.stat(&path).map_err(|e| format!("{e:?}"))?.is_none() {
        return Ok(None);
    }
    let bytes = files.read(&path).map_err(|e| format!("{e:?}"))?;
    String::from_utf8(bytes)
        .map(Some)
        .map_err(|e| e.to_string())
}

fn write_defaults(host: &dyn Host) {
    #[cfg(test)]
    if test_file::current().is_some() {
        return;
    }
    let Ok(path) = ConfigPath::new(FILE) else {
        return;
    };
    let text = config_codec::write(&PocketsConfig::DEFAULT);
    if let Err(e) = host.config_files().write(&path, text.as_bytes()) {
        eprintln!("[bottomless_pockets] Config could not be saved: {e:?}");
    }
}

/// The config file in memory for `reload` (tests): `Some(None)` is a missing file.
#[cfg(test)]
pub mod test_file {
    use std::cell::RefCell;

    thread_local! {
        static TEXT: RefCell<Option<Option<String>>> = const { RefCell::new(None) };
    }

    pub fn install(text: Option<&str>) {
        TEXT.with(|t| *t.borrow_mut() = Some(text.map(str::to_owned)));
    }

    pub fn current() -> Option<Option<String>> {
        TEXT.with(|t| t.borrow().clone())
    }
}
