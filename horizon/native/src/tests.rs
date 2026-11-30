//! Crate-level tests: the copied core stays in step with `rust/core`, and the spec files.

use std::path::PathBuf;

fn repo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// `src/core/*.rs` is a copy of `rust/core/src/*.rs`; only `config_codec.rs` differs (no serde
/// derive in a self-contained package).
#[test]
fn core_sync() {
    let core = repo().join("rust/core/src");
    if !core.is_dir() {
        return; // packaged copy, without the repository around it
    }
    let ours = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src/core");
    let mut checked = 0;
    for entry in std::fs::read_dir(&core).unwrap() {
        let path = entry.unwrap().path();
        let name = path.file_name().unwrap().to_str().unwrap().to_owned();
        if name == "lib.rs" || name == "config_codec.rs" {
            continue;
        }
        let theirs = std::fs::read_to_string(&path).unwrap();
        let mine = std::fs::read_to_string(ours.join(&name))
            .unwrap_or_else(|_| panic!("src/core/{name} is missing"));
        assert_eq!(
            mine, theirs,
            "src/core/{name} differs from rust/core/src/{name}"
        );
        checked += 1;
    }
    assert!(checked >= 12);
}

fn spec(file: &str) -> mod_api::serde_json::Value {
    let text = std::fs::read_to_string(repo().join("spec").join(file)).unwrap();
    mod_api::serde_json::from_str(&text).unwrap()
}

/// `spec/config.json` against this package's own `config_codec` (the one core file that is not
/// a verbatim copy).
#[test]
fn config_spec() {
    use crate::config::PocketsConfig;
    use crate::config_codec;
    use mod_api::serde_json::{self, Value};
    if !repo().join("spec").is_dir() {
        return;
    }
    let spec = spec("config.json");
    let as_json = |c: &PocketsConfig| -> Value {
        serde_json::from_str(&config_codec::write(c)).expect("written config is valid JSON")
    };
    assert_eq!(spec["defaults"], as_json(&PocketsConfig::DEFAULT));
    let cases = spec["cases"].as_array().unwrap();
    assert!(!cases.is_empty());
    for c in cases {
        let name = c["name"].as_str().unwrap();
        let r = config_codec::parse(c["json"].as_str().unwrap());
        let mut want = spec["defaults"].clone();
        for (k, v) in c["expect"].as_object().unwrap() {
            want[k] = v.clone();
        }
        assert_eq!(want, as_json(&r.config), "{name}");
        assert_eq!(
            c["warnings"].as_u64().unwrap() as usize,
            r.warnings.len(),
            "{name}"
        );
        assert_eq!(
            r.config,
            config_codec::parse(&config_codec::write(&r.config)).config,
            "{name}: round trip"
        );
    }
}

/// The hand-written writer gives `to_string_pretty`'s layout, in the Java field order.
#[test]
fn config_written_like_gson_pretty() {
    use crate::config::{PocketsConfig, StoreModifier};
    use crate::layout::Side;
    let c = PocketsConfig::new(
        5,
        0,
        vec![
            "#minecraft:shulker_boxes".into(),
            "say \"hi\"".replace(' ', "_"),
        ],
        false,
        true,
        Side::Left,
        true,
        StoreModifier::Alt,
        Vec::new(),
    )
    .unwrap();
    let text = crate::config_codec::write(&c);
    assert_eq!(
        text,
        "{\n  \"limitPerItem\": 5,\n  \"limitTotal\": 0,\n  \"blacklist\": [\n    \"#minecraft:shulker_boxes\",\n    \"say_\\\"hi\\\"\"\n  ],\n  \"storeEverythingWhenFull\": false,\n  \"sidebarEnabled\": true,\n  \"sidebarSide\": \"LEFT\",\n  \"showNotices\": true,\n  \"storeModifier\": \"ALT\",\n  \"excludedScreens\": []\n}"
    );
}

/// The language files are the Java mod's.
#[test]
fn lang_files_match_java() {
    let java = repo().join("java/src/main/resources/assets/bottomless_pockets/lang");
    if !java.is_dir() {
        return;
    }
    let ours = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("assets/bottomless_pockets/lang");
    for lang in ["en_us.json", "de_de.json"] {
        let a: mod_api::serde_json::Value =
            mod_api::serde_json::from_slice(&std::fs::read(java.join(lang)).unwrap()).unwrap();
        let b: mod_api::serde_json::Value =
            mod_api::serde_json::from_slice(&std::fs::read(ours.join(lang)).unwrap()).unwrap();
        let (a, b) = (a.as_object().unwrap(), b.as_object().unwrap());
        for (k, v) in a {
            assert_eq!(b.get(k), Some(v), "{lang}: {k}");
        }
    }
}
