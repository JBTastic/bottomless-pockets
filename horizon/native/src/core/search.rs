//! Lenient search (spec/search.md): terms separated by spaces, all must match. `text`, `@mod`,
//! `#tag`, wildcard `*`, `$tooltip`, `-term` negates.

use crate::item::ItemInfo;
use crate::jstring::{is_regex_space, lower, trim};
use crate::wildcard;

#[derive(Debug, Clone, PartialEq, Eq)]
enum TermKind {
    Namespace(String),
    Tag(String),
    Tooltip(String),
    Wildcard(String),
    Text(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Term {
    kind: TermKind,
    negate: bool,
}

impl Term {
    fn test(&self, i: &ItemInfo) -> bool {
        let hit = match &self.kind {
            TermKind::Namespace(ns) => lower(i.namespace()).contains(ns.as_str()),
            TermKind::Tag(tag) => i.tags.iter().any(|x| lower(x).contains(tag.as_str())),
            TermKind::Tooltip(text) => i.tooltip.iter().any(|x| lower(x).contains(text.as_str())),
            TermKind::Wildcard(p) => wildcard::matches_item(p, i),
            TermKind::Text(t) => {
                lower(&i.name).contains(t.as_str()) || lower(i.path()).contains(t.as_str())
            }
        };
        hit != self.negate
    }
}

/// A parsed search input.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchQuery {
    terms: Vec<Term>,
}

impl SearchQuery {
    /// Parses the input; never fails.
    pub fn parse(input: &str) -> Self {
        let mut terms = Vec::new();
        for raw in trim(input).split(is_regex_space) {
            if raw.is_empty() {
                continue;
            }
            let negate = raw.starts_with('-') && raw.len() > 1;
            let t = lower(if negate { &raw[1..] } else { raw });
            terms.push(Term {
                kind: term(t),
                negate,
            });
        }
        Self { terms }
    }

    /// No terms: matches everything.
    pub fn is_empty(&self) -> bool {
        self.terms.is_empty()
    }

    /// Whether all terms match the item.
    pub fn matches(&self, item: &ItemInfo) -> bool {
        self.terms.iter().all(|t| t.test(item))
    }
}

fn term(t: String) -> TermKind {
    if let Some(ns) = t.strip_prefix('@') {
        TermKind::Namespace(ns.to_owned())
    } else if let Some(tag) = t.strip_prefix('#') {
        TermKind::Tag(tag.to_owned())
    } else if let Some(text) = t.strip_prefix('$') {
        TermKind::Tooltip(text.to_owned())
    } else if t.contains('*') {
        TermKind::Wildcard(t)
    } else {
        TermKind::Text(t)
    }
}
