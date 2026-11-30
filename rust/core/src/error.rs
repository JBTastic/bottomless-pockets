//! Error types (the Java code throws `IllegalArgumentException` / `InvalidRuleException`).

use std::fmt;

/// An argument or configuration value was rejected; the message explains why.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InvalidArgument(pub String);

impl InvalidArgument {
    pub(crate) fn new(message: impl Into<String>) -> Self {
        Self(message.into())
    }

    /// Human-readable description.
    pub fn message(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for InvalidArgument {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for InvalidArgument {}

/// An auto-store rule could not be parsed (Java: `Rule.InvalidRuleException`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InvalidRule(pub String);

impl InvalidRule {
    pub(crate) fn new(message: impl Into<String>) -> Self {
        Self(message.into())
    }

    /// Human-readable description.
    pub fn message(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for InvalidRule {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for InvalidRule {}

/// Like in Java, where `InvalidRuleException extends IllegalArgumentException`.
impl From<InvalidRule> for InvalidArgument {
    fn from(e: InvalidRule) -> Self {
        Self(e.0)
    }
}
