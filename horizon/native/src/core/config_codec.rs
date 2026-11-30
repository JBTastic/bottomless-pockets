//! Reads and writes [`PocketsConfig`] as JSON; never fails, falls back to defaults with warnings.

use mod_api::serde_json::{self, Map, Value};

use crate::config::{PocketsConfig, StoreModifier};
use crate::jstring::{is_java_whitespace, upper};
use crate::layout::Side;
use crate::rule::Rule;

/// Parsed config plus one warning per rejected value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseResult {
    pub config: PocketsConfig,
    pub warnings: Vec<String>,
}

/// Parses the config file; never fails (problems become warnings).
pub fn parse(json: &str) -> ParseResult {
    let mut w = Vec::new();
    let o = match serde_json::from_str::<Value>(json) {
        Ok(Value::Object(map)) => map,
        Ok(_) => return defaults_with(w, "not an object".to_owned()),
        Err(e) => return defaults_with(w, e.to_string()),
    };
    let d = PocketsConfig::DEFAULT;
    let limit_per_item = long_field(&o, "limitPerItem", d.limit_per_item(), &mut w);
    let limit_total = long_field(&o, "limitTotal", d.limit_total(), &mut w);
    let blacklist = string_list(&o, "blacklist", d.blacklist(), Rule::is_valid, &mut w);
    let full = bool_field(
        &o,
        "storeEverythingWhenFull",
        d.store_everything_when_full(),
        &mut w,
    );
    let sidebar = bool_field(&o, "sidebarEnabled", d.sidebar_enabled(), &mut w);
    let side = enum_field(
        &o,
        "sidebarSide",
        Side::from_name,
        Side::name,
        d.sidebar_side(),
        &mut w,
    );
    let notices = bool_field(&o, "showNotices", d.show_notices(), &mut w);
    let modifier = enum_field(
        &o,
        "storeModifier",
        StoreModifier::from_name,
        StoreModifier::name,
        d.store_modifier(),
        &mut w,
    );
    let excluded = string_list(
        &o,
        "excludedScreens",
        d.excluded_screens(),
        |s| !s.chars().all(is_java_whitespace), // !isBlank()
        &mut w,
    );
    let config = PocketsConfig::new(
        limit_per_item,
        limit_total,
        blacklist,
        full,
        sidebar,
        side,
        notices,
        modifier,
        excluded,
    )
    .expect("all values are validated");
    ParseResult {
        config,
        warnings: w,
    }
}

fn defaults_with(mut warnings: Vec<String>, message: String) -> ParseResult {
    warnings.push(format!(
        "config is not valid JSON, using defaults: {message}"
    ));
    ParseResult {
        config: PocketsConfig::DEFAULT,
        warnings,
    }
}

/// Writes the config as pretty-printed JSON (2-space indent, fields in a fixed order).
///
/// Horizon copy: the SDK's `serde_json` has no `preserve_order` and the mod cannot add `serde`'s
/// derive, so the same text `serde_json::to_string_pretty` gives for the Java field order is
/// written by hand (`spec/config.json` checks it).
pub fn write(c: &PocketsConfig) -> String {
    let fields: [(&str, String); 9] = [
        ("limitPerItem", c.limit_per_item().to_string()),
        ("limitTotal", c.limit_total().to_string()),
        ("blacklist", string_array(c.blacklist())),
        (
            "storeEverythingWhenFull",
            c.store_everything_when_full().to_string(),
        ),
        ("sidebarEnabled", c.sidebar_enabled().to_string()),
        ("sidebarSide", json_string(c.sidebar_side().name())),
        ("showNotices", c.show_notices().to_string()),
        ("storeModifier", json_string(c.store_modifier().name())),
        ("excludedScreens", string_array(c.excluded_screens())),
    ];
    let body: Vec<String> = fields
        .iter()
        .map(|(k, v)| format!("  {}: {v}", json_string(k)))
        .collect();
    format!("{{\n{}\n}}", body.join(",\n"))
}

fn json_string(s: &str) -> String {
    serde_json::to_string(s).expect("a string serializes")
}

fn string_array(items: &[String]) -> String {
    if items.is_empty() {
        return "[]".to_owned();
    }
    let lines: Vec<String> = items
        .iter()
        .map(|s| format!("    {}", json_string(s)))
        .collect();
    format!("[\n{}\n  ]", lines.join(",\n"))
}

/// `2^63` as a double (Java's `(double) Long.MAX_VALUE`).
const TWO_POW_63: f64 = 9_223_372_036_854_775_808.0;

fn long_field(o: &Map<String, Value>, key: &str, def: i64, w: &mut Vec<String>) -> i64 {
    let Some(v) = o.get(key) else {
        return def;
    };
    if let Value::Number(n) = v {
        if let Some(i) = n.as_i64() {
            if i >= 0 {
                return i;
            }
        } else if n.as_u64().is_none() {
            // A fraction or an exponent: accepted if it is a whole number in range. Unlike Java,
            // 2^63 and above (which Java's Gson would wrap to a negative long) are rejected.
            if let Some(f) = n.as_f64()
                && f >= 0.0
                && f == f.trunc()
                && f < TWO_POW_63
            {
                return f as i64;
            }
        }
    }
    w.push(format!("{key}: expected a whole number >= 0, using {def}"));
    def
}

fn bool_field(o: &Map<String, Value>, key: &str, def: bool, w: &mut Vec<String>) -> bool {
    match o.get(key) {
        None => def,
        Some(Value::Bool(b)) => *b,
        Some(_) => {
            w.push(format!("{key}: expected true or false, using {def}"));
            def
        }
    }
}

fn enum_field<E: Copy>(
    o: &Map<String, Value>,
    key: &str,
    from_name: fn(&str) -> Option<E>,
    name: fn(E) -> &'static str,
    def: E,
    w: &mut Vec<String>,
) -> E {
    let Some(v) = o.get(key) else {
        return def;
    };
    if let Some(e) = v.as_str().and_then(|s| from_name(&upper(s))) {
        return e;
    }
    w.push(format!("{key}: unknown value, using {}", name(def)));
    def
}

fn string_list(
    o: &Map<String, Value>,
    key: &str,
    def: &[String],
    valid: impl Fn(&str) -> bool,
    w: &mut Vec<String>,
) -> Vec<String> {
    let Some(v) = o.get(key) else {
        return def.to_vec();
    };
    let Some(items) = v.as_array() else {
        w.push(format!("{key}: expected a list, using the default"));
        return def.to_vec();
    };
    let mut out = Vec::new();
    for x in items {
        match x.as_str() {
            Some(s) if valid(s) => out.push(s.to_owned()),
            _ => w.push(format!("{key}: skipped invalid entry {x}")),
        }
    }
    out
}
