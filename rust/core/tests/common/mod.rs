//! Loads the shared spec files from `spec/` at the repository root.
#![allow(dead_code)]

use std::fmt;
use std::path::PathBuf;

use serde::de::{Deserialize, DeserializeSeed, Deserializer, IgnoredAny, MapAccess, Visitor};
pub use serde_json::Value;

fn read(file: &str) -> String {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../spec")
        .join(file);
    std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("Spec file not readable: {}: {e}", path.display()))
}

pub fn load(file: &str) -> Value {
    serde_json::from_str(&read(file)).unwrap_or_else(|e| panic!("Spec file invalid: {file}: {e}"))
}

/// A JSON object's entries in file order (`serde_json::Value` sorts keys).
pub struct Ordered(pub Vec<(String, Value)>);

impl<'de> Deserialize<'de> for Ordered {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct V;
        impl<'de> Visitor<'de> for V {
            type Value = Ordered;
            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                f.write_str("a JSON object")
            }
            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Ordered, A::Error> {
                let mut out = Vec::new();
                while let Some(entry) = map.next_entry::<String, Value>()? {
                    out.push(entry);
                }
                Ok(Ordered(out))
            }
        }
        d.deserialize_map(V)
    }
}

/// The entries of the top-level object `key` of a spec file, in file order.
pub fn load_ordered(file: &str, key: &str) -> Vec<(String, Value)> {
    struct Seed<'k>(&'k str);
    impl<'de> DeserializeSeed<'de> for Seed<'_> {
        type Value = Option<Ordered>;
        fn deserialize<D: Deserializer<'de>>(self, d: D) -> Result<Self::Value, D::Error> {
            d.deserialize_map(self)
        }
    }
    impl<'de> Visitor<'de> for Seed<'_> {
        type Value = Option<Ordered>;
        fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
            f.write_str("a JSON object")
        }
        fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
            let mut found = None;
            while let Some(k) = map.next_key::<String>()? {
                if k == self.0 {
                    found = Some(map.next_value::<Ordered>()?);
                } else {
                    map.next_value::<IgnoredAny>()?;
                }
            }
            Ok(found)
        }
    }
    let text = read(file);
    let mut de = serde_json::Deserializer::from_str(&text);
    Seed(key)
        .deserialize(&mut de)
        .unwrap_or_else(|e| panic!("Spec file invalid: {file}: {e}"))
        .unwrap_or_else(|| panic!("{file}: missing {key}"))
        .0
}

pub fn int(v: &Value) -> i64 {
    v.as_i64().unwrap_or_else(|| panic!("not an integer: {v}"))
}

pub fn int32(v: &Value) -> i32 {
    i32::try_from(int(v)).unwrap_or_else(|_| panic!("not an int: {v}"))
}

pub fn boolean(v: &Value) -> bool {
    v.as_bool().unwrap_or_else(|| panic!("not a boolean: {v}"))
}

pub fn string(v: &Value) -> &str {
    v.as_str().unwrap_or_else(|| panic!("not a string: {v}"))
}

pub fn array(v: &Value) -> &Vec<Value> {
    v.as_array().unwrap_or_else(|| panic!("not an array: {v}"))
}

pub fn strings(v: &Value) -> Vec<String> {
    array(v).iter().map(|s| string(s).to_owned()).collect()
}
