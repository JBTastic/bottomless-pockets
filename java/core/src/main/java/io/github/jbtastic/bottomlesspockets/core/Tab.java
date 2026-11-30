package io.github.jbtastic.bottomlesspockets.core;

import java.util.Set;

/** Sidebar tabs (spec/tabs.json). */
public enum Tab {
	ALL(null), BLOCKS(ItemFlag.BLOCK), TOOLS(ItemFlag.TOOL), WEAPONS(ItemFlag.WEAPON), ARMOR(ItemFlag.ARMOR),
	FOOD(ItemFlag.FOOD), BOOKS(ItemFlag.BOOK), AUTO_STORE(null);

	private final ItemFlag flag;

	Tab(ItemFlag flag) {
		this.flag = flag;
	}

	public boolean shows(Set<ItemFlag> flags) {
		if (this == ALL) {
			return true;
		}
		return flag != null && flags.contains(flag);
	}
}
