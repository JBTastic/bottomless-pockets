package io.github.jbtastic.bottomlesspockets.core;

/** One sortable sidebar entry carrying any value. */
public record SortEntry<T>(T value, String id, String name, long amount, long changed) {
}
