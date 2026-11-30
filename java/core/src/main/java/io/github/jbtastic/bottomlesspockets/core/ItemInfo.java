package io.github.jbtastic.bottomlesspockets.core;

import java.util.List;
import java.util.Locale;
import java.util.Objects;

/**
 * What search and rules know about an item: its ID {@code namespace:path}, display name, tags
 * ({@code namespace:path}) and tooltip lines. Everything is compared case-insensitively.
 */
public record ItemInfo(String id, String name, List<String> tags, List<String> tooltip) {
	public ItemInfo {
		Objects.requireNonNull(id, "id");
		Objects.requireNonNull(name, "name");
		tags = List.copyOf(tags);
		tooltip = List.copyOf(tooltip);
	}

	public ItemInfo(String id, String name, List<String> tags) {
		this(id, name, tags, List.of());
	}

	public String namespace() {
		int colon = id.indexOf(':');
		return colon < 0 ? "minecraft" : id.substring(0, colon);
	}

	public String path() {
		int colon = id.indexOf(':');
		return colon < 0 ? id : id.substring(colon + 1);
	}

	/** Full ID with the default namespace added, lower case. */
	public String fullId() {
		return (namespace() + ":" + path()).toLowerCase(Locale.ROOT);
	}
}
