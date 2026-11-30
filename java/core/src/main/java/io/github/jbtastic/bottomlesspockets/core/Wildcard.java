package io.github.jbtastic.bottomlesspockets.core;

import java.util.Locale;

/** {@code *} = any number of characters; the pattern must match the whole text (case-insensitive). */
public final class Wildcard {
	private Wildcard() {
	}

	public static boolean matches(String pattern, String text) {
		String p = pattern.toLowerCase(Locale.ROOT);
		String t = text.toLowerCase(Locale.ROOT);
		int pi = 0;
		int ti = 0;
		int star = -1;
		int mark = 0;
		while (ti < t.length()) {
			if (pi < p.length() && p.charAt(pi) != '*' && p.charAt(pi) == t.charAt(ti)) {
				pi++;
				ti++;
			} else if (pi < p.length() && p.charAt(pi) == '*') {
				star = pi++;
				mark = ti;
			} else if (star >= 0) {
				pi = star + 1;
				ti = ++mark;
			} else {
				return false;
			}
		}
		while (pi < p.length() && p.charAt(pi) == '*') {
			pi++;
		}
		return pi == p.length();
	}

	/** A pattern with {@code :} is checked against the full ID, otherwise against the path only. */
	public static boolean matchesItem(String pattern, ItemInfo item) {
		return pattern.indexOf(':') >= 0 ? matches(pattern, item.fullId()) : matches(pattern, item.path());
	}
}
