package io.github.jbtastic.bottomlesspockets.core;

import java.util.ArrayList;
import java.util.List;
import java.util.Locale;
import java.util.function.Predicate;

/**
 * Lenient search (spec/search.md): terms separated by spaces, all must match. {@code text},
 * {@code @mod}, {@code #tag}, wildcard {@code *}, {@code $tooltip}, {@code -term} negates.
 */
public final class SearchQuery {
	private final List<Predicate<ItemInfo>> terms;

	private SearchQuery(List<Predicate<ItemInfo>> terms) {
		this.terms = List.copyOf(terms);
	}

	public static SearchQuery parse(String input) {
		List<Predicate<ItemInfo>> terms = new ArrayList<>();
		for (String raw : input.trim().split("\\s+")) {
			if (raw.isEmpty()) {
				continue;
			}
			boolean negate = raw.startsWith("-") && raw.length() > 1;
			String t = (negate ? raw.substring(1) : raw).toLowerCase(Locale.ROOT);
			Predicate<ItemInfo> p = term(t);
			terms.add(negate ? p.negate() : p);
		}
		return new SearchQuery(terms);
	}

	private static Predicate<ItemInfo> term(String t) {
		if (t.startsWith("@")) {
			String ns = t.substring(1);
			return i -> i.namespace().toLowerCase(Locale.ROOT).contains(ns);
		}
		if (t.startsWith("#")) {
			String tag = t.substring(1);
			return i -> i.tags().stream().anyMatch(x -> x.toLowerCase(Locale.ROOT).contains(tag));
		}
		if (t.startsWith("$")) {
			String text = t.substring(1);
			return i -> i.tooltip().stream().anyMatch(x -> x.toLowerCase(Locale.ROOT).contains(text));
		}
		if (t.indexOf('*') >= 0) {
			return i -> Wildcard.matchesItem(t, i);
		}
		return i -> i.name().toLowerCase(Locale.ROOT).contains(t) || i.path().toLowerCase(Locale.ROOT).contains(t);
	}

	public boolean isEmpty() {
		return terms.isEmpty();
	}

	public boolean matches(ItemInfo item) {
		for (Predicate<ItemInfo> t : terms) {
			if (!t.test(item)) {
				return false;
			}
		}
		return true;
	}
}
