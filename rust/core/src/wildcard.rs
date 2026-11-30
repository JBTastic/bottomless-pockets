//! `*` = any number of characters; the pattern must match the whole text (case-insensitive).

use crate::item::ItemInfo;
use crate::jstring::lower;

/// Whether `pattern` matches the whole `text`, ignoring case.
pub fn matches(pattern: &str, text: &str) -> bool {
    let p: Vec<char> = lower(pattern).chars().collect();
    let t: Vec<char> = lower(text).chars().collect();
    let mut pi = 0;
    let mut ti = 0;
    let mut star: Option<usize> = None;
    let mut mark = 0;
    while ti < t.len() {
        if pi < p.len() && p[pi] != '*' && p[pi] == t[ti] {
            pi += 1;
            ti += 1;
        } else if pi < p.len() && p[pi] == '*' {
            star = Some(pi);
            pi += 1;
            mark = ti;
        } else if let Some(s) = star {
            pi = s + 1;
            mark += 1;
            ti = mark;
        } else {
            return false;
        }
    }
    while pi < p.len() && p[pi] == '*' {
        pi += 1;
    }
    pi == p.len()
}

/// A pattern with `:` is checked against the full ID, otherwise against the path only.
pub fn matches_item(pattern: &str, item: &ItemInfo) -> bool {
    if pattern.contains(':') {
        matches(pattern, &item.full_id())
    } else {
        matches(pattern, item.path())
    }
}
