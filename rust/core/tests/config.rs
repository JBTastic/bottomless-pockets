mod common;

use bottomless_pockets_core::{PocketsConfig, config_codec};
use common::*;

fn as_json(c: &PocketsConfig) -> Value {
    serde_json::from_str(&config_codec::write(c)).expect("written config is valid JSON")
}

#[test]
fn defaults_match_spec() {
    let spec = load("config.json");
    assert_eq!(spec["defaults"], as_json(&PocketsConfig::DEFAULT));
    assert_eq!(PocketsConfig::DEFAULT, PocketsConfig::default());
}

#[test]
fn cases() {
    let spec = load("config.json");
    let cases = array(&spec["cases"]);
    assert!(!cases.is_empty());
    for c in cases {
        let name = string(&c["name"]);
        let r = config_codec::parse(string(&c["json"]));
        let mut want = spec["defaults"].clone();
        for (k, v) in c["expect"].as_object().expect("object") {
            want[k] = v.clone();
        }
        assert_eq!(want, as_json(&r.config), "{name}");
        assert_eq!(
            int(&c["warnings"]) as usize,
            r.warnings.len(),
            "{name}: {:?}",
            r.warnings
        );
        assert_eq!(
            r.config,
            config_codec::parse(&config_codec::write(&r.config)).config,
            "{name}: round trip"
        );
    }
}
