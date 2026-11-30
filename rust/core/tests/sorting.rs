mod common;

use bottomless_pockets_core::sorting::{self, SortEntry, SortOrder};
use common::*;

#[test]
fn cases() {
    let entries: Vec<SortEntry<String>> = load_ordered("sorting.json", "entries")
        .into_iter()
        .map(|(k, o)| {
            SortEntry::new(
                k,
                string(&o["id"]),
                string(&o["name"]),
                int(&o["amount"]),
                int(&o["changed"]),
            )
        })
        .collect();
    let spec = load("sorting.json");
    let cases = array(&spec["cases"]);
    assert!(!cases.is_empty());
    for c in cases {
        let order = SortOrder::from_name(string(&c["order"])).expect("order");
        let reversed = boolean(&c["reversed"]);
        let got: Vec<String> = sorting::sort(&entries, order, reversed)
            .into_iter()
            .map(|e| e.value)
            .collect();
        assert_eq!(
            strings(&c["expect"]),
            got,
            "{}{}",
            order.name(),
            if reversed { " reversed" } else { "" }
        );
    }
}

#[test]
fn next_cycles() {
    assert_eq!(SortOrder::Name, SortOrder::Amount.next());
    assert_eq!(SortOrder::Amount, SortOrder::Mod.next());
}
