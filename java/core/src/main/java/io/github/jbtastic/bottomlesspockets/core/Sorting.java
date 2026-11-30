package io.github.jbtastic.bottomlesspockets.core;

import java.util.ArrayList;
import java.util.Collections;
import java.util.Comparator;
import java.util.List;
import java.util.Locale;

/** Sorting of sidebar entries (spec/sorting.json). */
public final class Sorting {
	private Sorting() {
	}

	private static String lower(String s) {
		return s.toLowerCase(Locale.ROOT);
	}

	private static String namespace(String id) {
		int c = id.indexOf(':');
		return c < 0 ? "minecraft" : id.substring(0, c);
	}

	private static String path(String id) {
		int c = id.indexOf(':');
		return c < 0 ? id : id.substring(c + 1);
	}

	public static <T> Comparator<SortEntry<T>> comparator(SortOrder order) {
		Comparator<SortEntry<T>> tie = Comparator.<SortEntry<T>, String>comparing(e -> lower(e.id()))
				.thenComparing(e -> lower(e.name()));
		Comparator<SortEntry<T>> main = switch (order) {
			case AMOUNT -> Comparator.<SortEntry<T>>comparingLong(SortEntry::amount).reversed();
			case NAME -> Comparator.comparing(e -> lower(e.name()));
			case RECENT -> Comparator.<SortEntry<T>>comparingLong(SortEntry::changed).reversed();
			case MOD -> Comparator.<SortEntry<T>, String>comparing(e -> lower(namespace(e.id())))
					.thenComparing(e -> lower(path(e.id())));
		};
		return main.thenComparing(tie);
	}

	public static <T> List<SortEntry<T>> sort(List<SortEntry<T>> entries, SortOrder order, boolean reversed) {
		List<SortEntry<T>> out = new ArrayList<>(entries);
		out.sort(comparator(order));
		if (reversed) {
			Collections.reverse(out);
		}
		return out;
	}
}
