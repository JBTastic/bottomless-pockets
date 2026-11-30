mod common;

use std::collections::HashSet;

use bottomless_pockets_core::{ItemFlag, Tab};
use common::*;

#[test]
fn cases() {
    let items: Vec<(String, HashSet<ItemFlag>)> = load_ordered("tabs.json", "items")
        .into_iter()
        .map(|(k, v)| {
            let flags = array(&v)
                .iter()
                .map(|f| ItemFlag::from_name(&string(f).to_uppercase()).expect("flag"))
                .collect();
            (k, flags)
        })
        .collect();
    let spec = load("tabs.json");
    let cases = array(&spec["cases"]);
    assert!(!cases.is_empty());
    for c in cases {
        let tab = Tab::from_name(string(&c["tab"])).expect("tab");
        let got: Vec<String> = items
            .iter()
            .filter(|(_, f)| tab.shows(f))
            .map(|(k, _)| k.clone())
            .collect();
        assert_eq!(strings(&c["expect"]), got, "{}", tab.name());
    }
}
