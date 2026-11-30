//! Helpers that reproduce the semantics of Java's `String` methods.

use std::cmp::Ordering;

/// `s.toLowerCase(Locale.ROOT)`.
pub(crate) fn lower(s: &str) -> String {
    s.to_lowercase()
}

/// `s.toUpperCase(Locale.ROOT)`.
pub(crate) fn upper(s: &str) -> String {
    s.to_uppercase()
}

/// `String.trim()`: removes all characters `<= ' '` from both ends.
pub(crate) fn trim(s: &str) -> &str {
    s.trim_matches(|c: char| c <= ' ')
}

/// The characters of the regex `\s` (Java: `[ \t\n\x0B\f\r]`).
pub(crate) fn is_regex_space(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\n' | '\u{0B}' | '\u{0C}' | '\r')
}

/// `Character.isWhitespace(int)`: Unicode space separators except the non-breaking ones, plus
/// tab, line feed, vertical tab, form feed, carriage return and the separators U+001C..U+001F.
pub(crate) fn is_java_whitespace(c: char) -> bool {
    match c {
        '\t' | '\n' | '\u{0B}' | '\u{0C}' | '\r' | '\u{1C}'..='\u{1F}' => true,
        '\u{00A0}' | '\u{2007}' | '\u{202F}' => false,
        // Zs, Zl, Zp
        ' '
        | '\u{1680}'
        | '\u{2000}'..='\u{200A}'
        | '\u{2028}'
        | '\u{2029}'
        | '\u{205F}'
        | '\u{3000}' => true,
        _ => false,
    }
}

/// `a.compareTo(b)`: lexicographic by UTF-16 code units.
pub(crate) fn compare(a: &str, b: &str) -> Ordering {
    a.encode_utf16().cmp(b.encode_utf16())
}

/// `namespace` part of an ID (`minecraft` if there is no `:`).
pub(crate) fn namespace(id: &str) -> &str {
    id.find(':').map_or("minecraft", |c| &id[..c])
}

/// `path` part of an ID (the whole ID if there is no `:`).
pub(crate) fn path(id: &str) -> &str {
    id.find(':').map_or(id, |c| &id[c + 1..])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn java_semantics() {
        assert_eq!("a b", trim("\u{1}\t a b \n\u{0}"));
        assert_eq!("\u{3000}x", trim("\u{3000}x"), "trim only strips <= ' '");
        assert!(is_java_whitespace('\u{2003}'));
        assert!(!is_java_whitespace('\u{00A0}'));
        assert_eq!("i\u{307}", lower("\u{130}"));
        assert_eq!(Ordering::Less, compare("\u{FFFD}", "\u{1F600}").reverse());
        assert_eq!(
            ("create", "cog"),
            (namespace("create:cog"), path("create:cog"))
        );
        assert_eq!(("minecraft", "dirt"), (namespace("dirt"), path("dirt")));
    }
}
