mod common;

use bottomless_pockets_core::amount_format;
use common::*;

#[test]
fn cases() {
    let spec = load("format.json");
    let cases = array(&spec["cases"]);
    assert!(!cases.is_empty());
    for c in cases {
        let n = int(&c[0]);
        let want = string(&c[1]);
        assert_eq!(want, amount_format::compact(n), "{n} -> {want}");
    }
}
