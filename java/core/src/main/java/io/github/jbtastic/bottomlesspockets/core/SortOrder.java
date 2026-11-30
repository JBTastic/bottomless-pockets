package io.github.jbtastic.bottomlesspockets.core;

/** Sidebar order (spec/sorting.json). */
public enum SortOrder {
	AMOUNT, NAME, RECENT, MOD;

	public SortOrder next() {
		return values()[(ordinal() + 1) % values().length];
	}
}
