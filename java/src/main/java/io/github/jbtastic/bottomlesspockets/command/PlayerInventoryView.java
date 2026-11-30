package io.github.jbtastic.bottomlesspockets.command;

import net.minecraft.server.level.ServerPlayer;
import net.minecraft.world.Container;
import net.minecraft.world.entity.player.Player;
import net.minecraft.world.item.ItemStack;

/**
 * Another player's inventory as a 54-slot container for the admin view: slots 0-40 are the
 * player's inventory (hotbar, main, armor, offhand), the rest stays empty and refuses items.
 */
final class PlayerInventoryView implements Container {
	private final ServerPlayer owner;

	PlayerInventoryView(ServerPlayer owner) {
		this.owner = owner;
	}

	private int size() {
		return owner.getInventory().getContainerSize();
	}

	@Override
	public int getContainerSize() {
		return 54;
	}

	@Override
	public boolean isEmpty() {
		return owner.getInventory().isEmpty();
	}

	@Override
	public ItemStack getItem(int slot) {
		return slot < size() ? owner.getInventory().getItem(slot) : ItemStack.EMPTY;
	}

	@Override
	public ItemStack removeItem(int slot, int count) {
		return slot < size() ? owner.getInventory().removeItem(slot, count) : ItemStack.EMPTY;
	}

	@Override
	public ItemStack removeItemNoUpdate(int slot) {
		return slot < size() ? owner.getInventory().removeItemNoUpdate(slot) : ItemStack.EMPTY;
	}

	@Override
	public void setItem(int slot, ItemStack stack) {
		if (slot < size()) {
			owner.getInventory().setItem(slot, stack);
		}
	}

	@Override
	public boolean canPlaceItem(int slot, ItemStack stack) {
		return slot < size() && owner.getInventory().canPlaceItem(slot, stack);
	}

	@Override
	public void setChanged() {
		owner.getInventory().setChanged();
	}

	@Override
	public boolean stillValid(Player player) {
		return !owner.isRemoved();
	}

	@Override
	public void clearContent() {
		owner.getInventory().clearContent();
	}
}
