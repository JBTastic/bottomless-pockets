package io.github.jbtastic.bottomlesspockets.core;

import java.util.Locale;

/**
 * Exact auto-store rule (spec/search.md): {@code ns:path}, {@code path}, {@code #tag},
 * {@code @namespace}, wildcard; {@code !rule} = exception.
 */
public record Rule(String text, boolean exception, Kind kind, String value) {
	public enum Kind {
		ID, TAG, NAMESPACE, WILDCARD
	}

	public static final class InvalidRuleException extends IllegalArgumentException {
		public InvalidRuleException(String message) {
			super(message);
		}
	}

	public static boolean isValid(String text) {
		try {
			parse(text);
			return true;
		} catch (InvalidRuleException e) {
			return false;
		}
	}

	public static Rule parse(String input) {
		String text = input.trim();
		boolean exception = text.startsWith("!");
		String body = exception ? text.substring(1) : text;
		if (body.isEmpty()) {
			throw new InvalidRuleException("empty rule");
		}
		if (body.startsWith("!") || body.startsWith("$") || body.startsWith("-")) {
			throw new InvalidRuleException("not allowed in a rule: " + body.charAt(0));
		}
		if (body.chars().anyMatch(Character::isWhitespace)) {
			throw new InvalidRuleException("a rule has no spaces");
		}
		String b = body.toLowerCase(Locale.ROOT);
		if (b.startsWith("#")) {
			return new Rule(text, exception, Kind.TAG, withNamespace(require(b.substring(1))));
		}
		if (b.startsWith("@")) {
			return new Rule(text, exception, Kind.NAMESPACE, require(b.substring(1)));
		}
		if (b.indexOf('*') >= 0) {
			return new Rule(text, exception, Kind.WILDCARD, b);
		}
		return new Rule(text, exception, Kind.ID, withNamespace(b));
	}

	private static String require(String s) {
		if (s.isEmpty()) {
			throw new InvalidRuleException("rule needs a name");
		}
		return s;
	}

	private static String withNamespace(String s) {
		return s.indexOf(':') >= 0 ? s : "minecraft:" + s;
	}

	/** Whether the item matches the rule's pattern (ignoring whether it is an exception). */
	public boolean matches(ItemInfo item) {
		return switch (kind) {
			case ID -> item.fullId().equals(value);
			case TAG -> item.tags().stream().anyMatch(t -> withNamespace(t.toLowerCase(Locale.ROOT)).equals(value));
			case NAMESPACE -> item.namespace().toLowerCase(Locale.ROOT).equals(value);
			case WILDCARD -> Wildcard.matchesItem(value, item);
		};
	}
}
