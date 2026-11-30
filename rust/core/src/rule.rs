//! Exact auto-store rules (spec/search.md): `ns:path`, `path`, `#tag`, `@namespace`, wildcard;
//! `!rule` = exception. A [`RuleList`] combines rules with a [`RuleMode`].

use crate::error::InvalidRule;
use crate::item::ItemInfo;
use crate::jstring::{is_java_whitespace, lower, trim};
use crate::wildcard;

/// What a rule compares.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RuleKind {
    Id,
    Tag,
    Namespace,
    Wildcard,
}

/// One parsed rule. `text` is the trimmed input, `value` the normalized pattern.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Rule {
    pub text: String,
    pub exception: bool,
    pub kind: RuleKind,
    pub value: String,
}

impl Rule {
    /// Whether `text` is a valid rule.
    pub fn is_valid(text: &str) -> bool {
        Self::parse(text).is_ok()
    }

    /// Parses a rule; `$…`, `-…`, spaces, `!` alone and `!!…` are invalid.
    pub fn parse(input: &str) -> Result<Rule, InvalidRule> {
        let text = trim(input);
        let exception = text.starts_with('!');
        let body = if exception { &text[1..] } else { text };
        let Some(first) = body.chars().next() else {
            return Err(InvalidRule::new("empty rule"));
        };
        if matches!(first, '!' | '$' | '-') {
            return Err(InvalidRule::new(format!("not allowed in a rule: {first}")));
        }
        if body.chars().any(is_java_whitespace) {
            return Err(InvalidRule::new("a rule has no spaces"));
        }
        let b = lower(body);
        let make = |kind, value| Rule {
            text: text.to_owned(),
            exception,
            kind,
            value,
        };
        if let Some(tag) = b.strip_prefix('#') {
            return Ok(make(RuleKind::Tag, with_namespace(require(tag)?)));
        }
        if let Some(ns) = b.strip_prefix('@') {
            return Ok(make(RuleKind::Namespace, require(ns)?.to_owned()));
        }
        if b.contains('*') {
            return Ok(make(RuleKind::Wildcard, b));
        }
        let id = with_namespace(&b);
        Ok(make(RuleKind::Id, id))
    }

    /// Whether the item matches the rule's pattern (ignoring whether it is an exception).
    pub fn matches(&self, item: &ItemInfo) -> bool {
        match self.kind {
            RuleKind::Id => item.full_id() == self.value,
            RuleKind::Tag => item
                .tags
                .iter()
                .any(|t| with_namespace(&lower(t)) == self.value),
            RuleKind::Namespace => lower(item.namespace()) == self.value,
            RuleKind::Wildcard => wildcard::matches_item(&self.value, item),
        }
    }
}

fn require(s: &str) -> Result<&str, InvalidRule> {
    if s.is_empty() {
        Err(InvalidRule::new("rule needs a name"))
    } else {
        Ok(s)
    }
}

fn with_namespace(s: &str) -> String {
    if s.contains(':') {
        s.to_owned()
    } else {
        format!("minecraft:{s}")
    }
}

/// WHITELIST = store what is listed; BLACKLIST = store what is not listed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RuleMode {
    Whitelist,
    Blacklist,
}

impl RuleMode {
    pub const VALUES: [RuleMode; 2] = [RuleMode::Whitelist, RuleMode::Blacklist];

    /// The Java constant name, e.g. `WHITELIST`.
    pub fn name(self) -> &'static str {
        match self {
            RuleMode::Whitelist => "WHITELIST",
            RuleMode::Blacklist => "BLACKLIST",
        }
    }

    /// Like Java's `valueOf`: the exact constant name.
    pub fn from_name(name: &str) -> Option<Self> {
        Self::VALUES.into_iter().find(|v| v.name() == name)
    }
}

/// Rules plus mode: an item is listed if a normal rule matches and no exception does.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct RuleList {
    pub mode: RuleMode,
    pub rules: Vec<Rule>,
}

impl RuleList {
    pub const EMPTY_WHITELIST: RuleList = RuleList {
        mode: RuleMode::Whitelist,
        rules: Vec::new(),
    };

    pub fn new(mode: RuleMode, rules: Vec<Rule>) -> Self {
        Self { mode, rules }
    }

    /// Parses every text; the first invalid one is the error.
    pub fn parse<S: AsRef<str>>(mode: RuleMode, texts: &[S]) -> Result<Self, InvalidRule> {
        let rules = texts
            .iter()
            .map(|t| Rule::parse(t.as_ref()))
            .collect::<Result<Vec<_>, _>>()?;
        Ok(Self { mode, rules })
    }

    /// A normal rule matches and no exception does.
    pub fn is_listed(&self, item: &ItemInfo) -> bool {
        let mut listed = false;
        for r in &self.rules {
            if r.matches(item) {
                if r.exception {
                    return false;
                }
                listed = true;
            }
        }
        listed
    }

    /// Whether the item gets stored automatically.
    pub fn should_store(&self, item: &ItemInfo) -> bool {
        match self.mode {
            RuleMode::Whitelist => self.is_listed(item),
            RuleMode::Blacklist => !self.is_listed(item),
        }
    }

    pub fn texts(&self) -> Vec<String> {
        self.rules.iter().map(|r| r.text.clone()).collect()
    }

    /// Adds the rule unless one with the same text exists.
    pub fn with_rule(&self, rule: Rule) -> Self {
        if self.rules.iter().any(|r| r.text == rule.text) {
            return self.clone();
        }
        let mut next = self.rules.clone();
        next.push(rule);
        Self::new(self.mode, next)
    }

    /// Removes every rule with this text.
    pub fn without_rule(&self, text: &str) -> Self {
        Self::new(
            self.mode,
            self.rules
                .iter()
                .filter(|r| r.text != text)
                .cloned()
                .collect(),
        )
    }

    pub fn with_mode(&self, mode: RuleMode) -> Self {
        Self::new(mode, self.rules.clone())
    }
}
