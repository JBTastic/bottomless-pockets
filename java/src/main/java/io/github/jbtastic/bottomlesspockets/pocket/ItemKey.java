package io.github.jbtastic.bottomlesspockets.pocket;

import net.minecraft.core.Holder;
import net.minecraft.core.component.DataComponentPatch;
import net.minecraft.world.item.Item;
import net.minecraft.world.item.ItemStack;

/** An item kind in the infinite inventory: item plus data components (count ignored). */
public record ItemKey(Holder<Item> item, DataComponentPatch components) {
	public static ItemKey of(ItemStack stack) {
		return new ItemKey(stack.typeHolder(), stack.getComponentsPatch());
	}

	public ItemStack toStack(int count) {
		return new ItemStack(item, count, components);
	}

	public int maxStackSize() {
		return toStack(1).getMaxStackSize();
	}

	public String id() {
		return item.getRegisteredName();
	}
}
