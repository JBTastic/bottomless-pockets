package io.github.jbtastic.bottomlesspockets.pocket;

import io.github.jbtastic.bottomlesspockets.core.Rule;
import io.github.jbtastic.bottomlesspockets.core.RuleList;
import io.github.jbtastic.bottomlesspockets.core.RuleMode;
import io.github.jbtastic.bottomlesspockets.core.SortOrder;
import io.github.jbtastic.bottomlesspockets.core.Storage;
import io.github.jbtastic.bottomlesspockets.core.Tab;
import java.util.ArrayList;
import java.util.List;
import java.util.Optional;
import net.minecraft.core.HolderLookup;
import net.minecraft.nbt.CompoundTag;
import net.minecraft.nbt.ListTag;
import net.minecraft.nbt.NbtOps;
import net.minecraft.nbt.StringTag;
import net.minecraft.nbt.Tag;
import net.minecraft.resources.RegistryOps;
import net.minecraft.world.item.ItemStack;

/** One player's infinite inventory in one world: items, auto-store rules, UI settings. */
public final class PocketData {
	private static final int VERSION = 1;

	private final Storage<ItemKey> storage;
	private RuleList rules = RuleList.EMPTY_WHITELIST;
	private boolean autoStore = true;
	private SortOrder sort = SortOrder.AMOUNT;
	private boolean reversed;
	private Tab tab = Tab.ALL;
	private boolean settingsDirty;

	public PocketData(long limitPerItem, long limitTotal) {
		storage = new Storage<>(limitPerItem, limitTotal);
	}

	public Storage<ItemKey> storage() {
		return storage;
	}

	public RuleList rules() {
		return rules;
	}

	public void setRules(RuleList rules) {
		this.rules = rules;
		settingsDirty = true;
	}

	public boolean addRule(String text) {
		Rule rule = Rule.parse(text);
		RuleList next = rules.withRule(rule);
		if (next == rules) {
			return false;
		}
		setRules(next);
		return true;
	}

	public boolean removeRule(String text) {
		RuleList next = rules.withoutRule(text.trim());
		if (next.rules().size() == rules.rules().size()) {
			return false;
		}
		setRules(next);
		return true;
	}

	public void setMode(RuleMode mode) {
		setRules(rules.withMode(mode));
	}

	public boolean autoStore() {
		return autoStore;
	}

	public void setAutoStore(boolean value) {
		autoStore = value;
		settingsDirty = true;
	}

	public SortOrder sort() {
		return sort;
	}

	public boolean reversed() {
		return reversed;
	}

	public Tab tab() {
		return tab;
	}

	public void setView(SortOrder sort, boolean reversed, Tab tab) {
		this.sort = sort;
		this.reversed = reversed;
		this.tab = tab;
		settingsDirty = true;
	}

	public boolean isDirty() {
		return settingsDirty || storage.isDirty();
	}

	public void clearDirty() {
		settingsDirty = false;
		storage.clearDirty();
	}

	public CompoundTag save(HolderLookup.Provider registries) {
		RegistryOps<Tag> ops = registries.createSerializationContext(NbtOps.INSTANCE);
		CompoundTag root = new CompoundTag();
		root.putInt("version", VERSION);
		ListTag items = new ListTag();
		for (ItemKey key : storage.keys()) {
			Optional<Tag> stack = ItemStack.CODEC.encodeStart(ops, key.toStack(1)).result();
			if (stack.isEmpty()) {
				continue;
			}
			CompoundTag entry = new CompoundTag();
			entry.put("item", stack.get());
			entry.putLong("amount", storage.amount(key));
			entry.putLong("changed", storage.changed(key));
			items.add(entry);
		}
		root.put("items", items);
		ListTag ruleTags = new ListTag();
		rules.texts().forEach(t -> ruleTags.add(StringTag.valueOf(t)));
		root.put("rules", ruleTags);
		root.putString("mode", rules.mode().name());
		root.putBoolean("autoStore", autoStore);
		root.putString("sort", sort.name());
		root.putBoolean("reversed", reversed);
		root.putString("tab", tab.name());
		return root;
	}

	/** Reads what is valid and skips the rest (unknown items from removed mods, broken rules). */
	public static PocketData load(CompoundTag root, HolderLookup.Provider registries, long limitPerItem,
			long limitTotal) {
		RegistryOps<Tag> ops = registries.createSerializationContext(NbtOps.INSTANCE);
		PocketData data = new PocketData(limitPerItem, limitTotal);
		for (Tag t : root.getListOrEmpty("items")) {
			if (!(t instanceof CompoundTag entry)) {
				continue;
			}
			Optional<ItemStack> stack = entry.get("item") == null ? Optional.empty()
					: ItemStack.CODEC.parse(ops, entry.get("item")).result();
			stack.ifPresent(s -> data.storage.restore(ItemKey.of(s), entry.getLongOr("amount", 0),
					entry.getLongOr("changed", 0)));
		}
		List<Rule> rules = new ArrayList<>();
		for (Tag t : root.getListOrEmpty("rules")) {
			t.asString().filter(Rule::isValid).ifPresent(s -> rules.add(Rule.parse(s)));
		}
		data.rules = new RuleList(parseEnum(RuleMode.class, root.getStringOr("mode", ""), RuleMode.WHITELIST), rules);
		data.autoStore = root.getBooleanOr("autoStore", true);
		data.sort = parseEnum(SortOrder.class, root.getStringOr("sort", ""), SortOrder.AMOUNT);
		data.reversed = root.getBooleanOr("reversed", false);
		data.tab = parseEnum(Tab.class, root.getStringOr("tab", ""), Tab.ALL);
		return data;
	}

	private static <E extends Enum<E>> E parseEnum(Class<E> type, String name, E fallback) {
		try {
			return Enum.valueOf(type, name);
		} catch (IllegalArgumentException e) {
			return fallback;
		}
	}
}
