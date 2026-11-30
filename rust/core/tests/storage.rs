mod common;

use std::collections::HashMap;

use bottomless_pockets_core::Storage;
use common::*;

fn run(s: &mut Storage<String>, steps: &Value, name: &str) {
    for (i, st) in array(steps).iter().enumerate() {
        let step = i + 1;
        match string(&st[0]) {
            "insert" => assert_eq!(
                int(&st[3]),
                s.insert(string(&st[1]).to_owned(), int(&st[2])),
                "{name}: step {step}"
            ),
            "extract" => assert_eq!(
                int(&st[4]),
                s.extract(&string(&st[1]).to_owned(), int(&st[2]), int32(&st[3])),
                "{name}: step {step}"
            ),
            "expect" => {
                let want: HashMap<String, i64> = st[1]
                    .as_object()
                    .expect("object")
                    .iter()
                    .map(|(k, v)| (k.clone(), int(v)))
                    .collect();
                assert_eq!(want, s.snapshot(), "{name}: step {step}");
            }
            other => panic!("unknown step {other}"),
        }
    }
}

#[test]
fn cases() {
    let spec = load("storage.json");
    let cases = array(&spec["cases"]);
    assert!(!cases.is_empty());
    for c in cases {
        let name = string(&c["name"]);
        let per_item = c.get("limitPerItem").map_or(0, int);
        let total = c.get("limitTotal").map_or(0, int);
        let mut s = Storage::new(per_item, total).expect("valid limits");
        run(&mut s, &c["steps"], name);
    }
}

#[test]
fn change_order() {
    let spec = load("storage.json");
    let c = &spec["changeOrder"];
    let mut s = Storage::new(0, 0).unwrap();
    run(&mut s, &c["steps"], "changeOrder");
    for (k, v) in c["expect"].as_object().expect("object") {
        assert_eq!(int(v), s.changed(k), "{k}");
    }
}

#[test]
fn dirty_flag() {
    let mut s: Storage<String> = Storage::new(0, 0).unwrap();
    assert!(!s.is_dirty());
    s.insert("dirt".into(), 0);
    assert!(!s.is_dirty(), "rejected change is not dirty");
    s.insert("dirt".into(), 1);
    assert!(s.is_dirty());
    s.clear_dirty();
    s.extract(&"dirt".into(), 1, 64);
    assert!(s.is_dirty());
}

#[test]
fn restore_keeps_counters() {
    let mut s: Storage<String> = Storage::new(0, 0).unwrap();
    s.restore("dirt".into(), 10, 7);
    assert_eq!(10, s.amount(&"dirt".into()));
    assert_eq!(7, s.changed(&"dirt".into()));
    assert!(!s.is_dirty(), "restore does not mark the storage dirty");
    s.insert("stone".into(), 8);
    s.clear_dirty();
    assert_eq!(
        8,
        s.changed(&"stone".into()),
        "counter continues after the highest restored value"
    );
    assert!(!s.is_dirty(), "restoring is not a change");
    s.restore("dirt".into(), 20, 7);
    assert_eq!(
        28,
        s.total(),
        "restoring a key again replaces it (20 dirt + 8 stone)"
    );
}

#[test]
fn negative_limits_are_rejected() {
    assert!(Storage::<String>::new(-1, 0).is_err());
    assert!(Storage::<String>::new(0, -1).is_err());
}

#[test]
fn keys_keep_insertion_order() {
    let mut s: Storage<String> = Storage::new(0, 0).unwrap();
    for k in ["stone", "dirt", "apple"] {
        s.insert(k.into(), 1);
    }
    s.insert("stone".into(), 5);
    assert_eq!(vec!["stone", "dirt", "apple"], s.keys());
    assert_eq!(8, s.total());
}
