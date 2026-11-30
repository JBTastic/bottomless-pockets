mod common;

use bottomless_pockets_core::{Side, SidebarLayout};
use common::*;

#[test]
fn cases() {
    let spec = load("layout.json");
    let cases = array(&spec["cases"]);
    assert!(!cases.is_empty());
    for c in cases {
        let side = Side::from_name(string(&c["side"])).expect("side");
        let l = SidebarLayout::compute(
            int32(&c["screen"]),
            int32(&c["left"]),
            int32(&c["right"]),
            side,
        );
        assert_eq!(int32(&c["columns"]), l.columns, "columns: {c}");
        assert_eq!(int32(&c["x"]), l.x, "x: {c}");
        assert_eq!(int32(&c["width"]), l.width, "width: {c}");
    }
}

#[test]
fn constants_match_spec() {
    let k = &load("layout.json")["constants"];
    assert_eq!(int32(&k["margin"]), SidebarLayout::MARGIN);
    assert_eq!(int32(&k["edge"]), SidebarLayout::EDGE);
    assert_eq!(int32(&k["cell"]), SidebarLayout::CELL);
    assert_eq!(int32(&k["frame"]), SidebarLayout::FRAME);
    assert_eq!(int32(&k["scrollbar"]), SidebarLayout::SCROLLBAR);
    assert_eq!(int32(&k["minColumns"]), SidebarLayout::MIN_COLUMNS);
    assert_eq!(int32(&k["maxColumns"]), SidebarLayout::MAX_COLUMNS);
}
