package de.jbtastic.bottomlesspockets.pocket;

import de.jbtastic.bottomlesspockets.config.ConfigManager;
import de.jbtastic.bottomlesspockets.network.Payloads;
import net.fabricmc.fabric.api.networking.v1.ServerPlayNetworking;
import net.minecraft.server.level.ServerPlayer;
import net.minecraft.world.entity.item.ItemEntity;
import net.minecraft.util.Prediction;
import net.minecraft.world.inventory.AbstractContainerMenu;
import net.minecraft.world.inventory.FurnaceResultSlot;
import net.minecraft.world.inventory.MerchantResultSlot;
import net.minecraft.world.inventory.ResultContainer;
import net.minecraft.world.inventory.ResultSlot;
import net.minecraft.world.inventory.Slot;
import net.minecraft.world.item.ItemStack;

/**
 * What the server does for the client's intents. Every method checks everything itself: the
 * client may send anything.
 */
public final class PocketActions {
	private PocketActions() {
	}

	/** Items on the blacklist are never stored (config). */
	public static boolean allowed(ItemStack stack) {
		return !stack.isEmpty() && !ConfigManager.get().blacklistRules().isListed(ItemInfos.info(stack));
	}

	/** Stores as much of {@code stack} as possible and shrinks it by that amount. */
	public static long store(ServerPlayer player, ItemStack stack) {
		if (!allowed(stack)) {
			return 0;
		}
		long accepted = PocketManager.get(player).storage().insert(ItemKey.of(stack), stack.getCount());
		if (accepted > 0) {
			stack.shrink((int) accepted);
			PocketManager.markSync(player);
		}
		return accepted;
	}

	public static void handle(ServerPlayer player, Payloads.ActionRequest r) {
		switch (r.action()) {
			case TAKE_STACK -> take(player, r.key(), false);
			case TAKE_HALF -> take(player, r.key(), true);
			case TAKE_TO_INVENTORY -> takeToInventory(player, r.key());
			case STORE_CARRIED -> storeCarried(player);
			case STORE_SLOT -> storeSlot(player, r.slot());
			case STORE_MATCHING -> storeMatching(player, r.slot(), r.key());
			case DROP -> drop(player, r.key(), r.slot());
			case TOGGLE_AUTO_STORE -> {
				PocketData data = PocketManager.get(player);
				data.setAutoStore(!data.autoStore());
				PocketManager.markSync(player);
			}
		}
	}

	/** Takes a stack (or half of one) onto the cursor; only if the cursor is empty or holds the same item. */
	public static void take(ServerPlayer player, ItemStack keyStack, boolean half) {
		if (keyStack.isEmpty()) {
			return;
		}
		AbstractContainerMenu menu = player.containerMenu;
		ItemKey key = ItemKey.of(keyStack);
		int max = key.maxStackSize();
		ItemStack carried = menu.getCarried();
		long have = PocketManager.get(player).storage().amount(key);
		long want = half ? (Math.min(have, max) + 1) / 2 : max;
		if (carried.isEmpty()) {
			long n = PocketManager.get(player).storage().extract(key, want, max);
			if (n > 0) {
				menu.setCarried(key.toStack((int) n));
			}
		} else if (ItemStack.isSameItemSameComponents(carried, keyStack)) {
			int room = carried.getMaxStackSize() - carried.getCount();
			long n = PocketManager.get(player).storage().extract(key, Math.min(want, room), max);
			carried.grow((int) n);
		} else {
			return;
		}
		menu.broadcastChanges();
		PocketManager.markSync(player);
	}

	/**
	 * Drop key over a sidebar entry: throws {@code count} of the item (1, or a stack with Ctrl), at
	 * most a stack and what is stored, from the player as a menu's throw does. Returns the thrown
	 * item, null when nothing was thrown.
	 */
	public static ItemEntity drop(ServerPlayer player, ItemStack keyStack, int count) {
		if (keyStack.isEmpty() || count <= 0) {
			return null;
		}
		ItemKey key = ItemKey.of(keyStack);
		int max = key.maxStackSize();
		long n = PocketManager.get(player).storage().extract(key, Math.min(count, max), max);
		if (n <= 0) {
			return null;
		}
		PocketManager.markSync(player);
		// AbstractContainerMenu's THROW: Player.drop(stack, true, ...); the client predicted no swing
		return player.drop(key.toStack((int) n), true, Prediction.SERVER_ONLY);
	}

	/** Takes a stack straight into the player's inventory; what does not fit goes back. */
	public static void takeToInventory(ServerPlayer player, ItemStack keyStack) {
		if (keyStack.isEmpty()) {
			return;
		}
		ItemKey key = ItemKey.of(keyStack);
		long n = PocketManager.get(player).storage().extract(key, key.maxStackSize(), key.maxStackSize());
		if (n <= 0) {
			return;
		}
		ItemStack stack = key.toStack((int) n);
		player.getInventory().add(stack);
		if (!stack.isEmpty()) {
			PocketManager.get(player).storage().insert(key, stack.getCount());
		}
		player.containerMenu.broadcastChanges();
		PocketManager.markSync(player);
	}

	public static void storeCarried(ServerPlayer player) {
		AbstractContainerMenu menu = player.containerMenu;
		ItemStack carried = menu.getCarried();
		if (store(player, carried) > 0) {
			menu.setCarried(carried.isEmpty() ? ItemStack.EMPTY : carried);
			menu.broadcastChanges();
		}
	}

	/** Result slots (crafting, furnace, trading, anvil...) are never emptied into the storage. */
	public static boolean storable(Slot slot, ServerPlayer player) {
		return slot.hasItem() && slot.mayPickup(player) && !(slot instanceof ResultSlot)
				&& !(slot instanceof FurnaceResultSlot) && !(slot instanceof MerchantResultSlot)
				&& !(slot.container instanceof ResultContainer);
	}

	public static void storeSlot(ServerPlayer player, int index) {
		AbstractContainerMenu menu = player.containerMenu;
		if (index < 0 || index >= menu.slots.size()) {
			return;
		}
		if (storeFrom(player, menu.slots.get(index))) {
			menu.broadcastChanges();
		}
	}

	private static boolean storeFrom(ServerPlayer player, Slot slot) {
		if (!storable(slot, player) || !allowed(slot.getItem())) {
			return false;
		}
		ItemStack stack = slot.getItem();
		ItemKey key = ItemKey.of(stack);
		long accepted = PocketManager.get(player).storage().insert(key, stack.getCount());
		if (accepted <= 0) {
			return false;
		}
		ItemStack taken = slot.safeTake((int) accepted, (int) accepted, player);
		long missing = accepted - taken.getCount();
		if (missing > 0) {
			// the slot gave less than expected: give the difference back
			PocketManager.get(player).storage().extract(key, missing, Integer.MAX_VALUE);
		}
		PocketManager.markSync(player);
		return true;
	}

	public static void storeMatching(ServerPlayer player, int index) {
		storeMatching(player, index, ItemStack.EMPTY);
	}

	/**
	 * Ctrl+double-click: stores every stack of the same item from all slots of the open menu. The
	 * item is taken from the slot, else from {@code reference} (the first click already stored the
	 * slot's stack), else from the cursor.
	 */
	public static void storeMatching(ServerPlayer player, int index, ItemStack reference) {
		AbstractContainerMenu menu = player.containerMenu;
		if (index < 0 || index >= menu.slots.size()) {
			return;
		}
		ItemStack ref = menu.slots.get(index).getItem().copy();
		if (ref.isEmpty()) {
			ref = reference.copy();
		}
		if (ref.isEmpty()) {
			ref = menu.getCarried().copy();
		}
		if (ref.isEmpty()) {
			return;
		}
		boolean changed = false;
		for (Slot slot : menu.slots) {
			if (ItemStack.isSameItemSameComponents(slot.getItem(), ref)) {
				changed |= storeFrom(player, slot);
			}
		}
		if (ItemStack.isSameItemSameComponents(menu.getCarried(), ref)) {
			storeCarried(player);
		}
		if (changed) {
			menu.broadcastChanges();
		}
	}

	/**
	 * Auto-store on pickup. {@code inventoryFull}: the vanilla inventory had no room; then everything
	 * is stored if the config says so, otherwise only by the rules.
	 */
	public static long autoStore(ServerPlayer player, ItemStack stack, boolean inventoryFull) {
		PocketData data = PocketManager.get(player);
		if (!data.autoStore() || stack.isEmpty()) {
			return 0;
		}
		boolean byRules = data.rules().shouldStore(ItemInfos.info(stack));
		boolean byFull = inventoryFull && ConfigManager.get().storeEverythingWhenFull();
		if (!byRules && !byFull) {
			return 0;
		}
		ItemStack shown = stack.copyWithCount(1);
		long stored = store(player, stack);
		if (stored > 0 && ServerPlayNetworking.canSend(player, Payloads.Notice.TYPE)) {
			ServerPlayNetworking.send(player, new Payloads.Notice(shown, stored));
		}
		return stored;
	}
}
