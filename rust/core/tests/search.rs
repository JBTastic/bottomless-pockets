mod common;

use std::collections::BTreeSet;

use bottomless_pockets_core::{ItemInfo, Rule, RuleList, RuleMode, SearchQuery};
use common::*;

fn items(spec: &Value) -> Vec<(String, ItemInfo)> {
    spec["items"]
        .as_object()
        .expect("items")
        .iter()
        .map(|(k, o)| {
            let item = ItemInfo::new(
                string(&o["id"]),
                string(&o["name"]),
                strings(&o["tags"]),
                strings(&o["tooltip"]),
            );
            (k.clone(), item)
        })
        .collect()
}

fn matching(items: &[(String, ItemInfo)], p: impl Fn(&ItemInfo) -> bool) -> BTreeSet<String> {
    items
        .iter()
        .filter(|(_, i)| p(i))
        .map(|(k, _)| k.clone())
        .collect()
}

fn expected(c: &Value, key: &str) -> BTreeSet<String> {
    strings(&c[key]).into_iter().collect()
}

#[test]
fn search() {
    let spec = load("search.json");
    let items = items(&spec);
    let cases = array(&spec["search"]);
    assert!(!cases.is_empty());
    for c in cases {
        let q = string(&c["query"]);
        let query = SearchQuery::parse(q);
        assert_eq!(
            expected(c, "expect"),
            matching(&items, |i| query.matches(i)),
            "search '{q}'"
        );
    }
}

#[test]
fn rules() {
    let spec = load("search.json");
    let items = items(&spec);
    let cases = array(&spec["rules"]);
    assert!(!cases.is_empty());
    for c in cases {
        let r = string(&c["rule"]);
        if c.get("error").and_then(Value::as_bool) == Some(true) {
            assert!(Rule::parse(r).is_err(), "rule '{r}' must be invalid");
            assert!(!Rule::is_valid(r), "rule '{r}'");
            continue;
        }
        let rule = Rule::parse(r).unwrap_or_else(|e| panic!("rule '{r}': {e}"));
        assert_eq!(
            expected(c, "expect"),
            matching(&items, |i| rule.matches(i)),
            "rule '{r}'"
        );
    }
}

#[test]
fn rulesets() {
    let spec = load("search.json");
    let items = items(&spec);
    let cases = array(&spec["rulesets"]);
    assert!(!cases.is_empty());
    for c in cases {
        let mode = RuleMode::from_name(&string(&c["mode"]).to_uppercase()).expect("mode");
        let rules = strings(&c["rules"]);
        let list = RuleList::parse(mode, &rules).expect("valid rules");
        assert_eq!(
            expected(c, "store"),
            matching(&items, |i| list.should_store(i)),
            "{} {rules:?}",
            mode.name()
        );
    }
}
