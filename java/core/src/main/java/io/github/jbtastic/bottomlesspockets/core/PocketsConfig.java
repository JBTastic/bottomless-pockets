package io.github.jbtastic.bottomlesspockets.core;

import java.util.List;
import java.util.Objects;

/**
 * Mod configuration (spec/config.json). Server: limits, blacklist (rules; matching items are
 * never stored), what happens when the inventory is full. Client: sidebar and notices.
 */
public record PocketsConfig(long limitPerItem, long limitTotal, List<String> blacklist,
		boolean storeEverythingWhenFull, boolean sidebarEnabled, SidebarLayout.Side sidebarSide, boolean showNotices,
		StoreModifier storeModifier, List<String> excludedScreens) {
	public enum StoreModifier {
		CTRL, ALT, SHIFT
	}

	public static final PocketsConfig DEFAULT = new PocketsConfig(0, 0, List.of(), true, true,
			SidebarLayout.Side.RIGHT, true, StoreModifier.CTRL, List.of());

	public PocketsConfig {
		if (limitPerItem < 0 || limitTotal < 0) {
			throw new IllegalArgumentException("limits must be >= 0");
		}
		blacklist = List.copyOf(blacklist);
		blacklist.forEach(Rule::parse);
		Objects.requireNonNull(sidebarSide, "sidebarSide");
		Objects.requireNonNull(storeModifier, "storeModifier");
		excludedScreens = List.copyOf(excludedScreens);
	}

	/** Blacklist as a rule list: listed = never stored. */
	public RuleList blacklistRules() {
		return RuleList.parse(RuleMode.WHITELIST, blacklist);
	}
}
