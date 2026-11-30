package io.github.jbtastic.bottomlesspockets.pocket;

import io.github.jbtastic.bottomlesspockets.core.ItemFlag;
import io.github.jbtastic.bottomlesspockets.core.ItemInfo;
import java.util.EnumSet;
import java.util.List;
import java.util.Set;
import net.minecraft.core.component.DataComponents;
import net.minecraft.tags.ItemTags;
import net.minecraft.world.entity.EquipmentSlot;
import net.minecraft.world.item.BlockItem;
import net.minecraft.world.item.ItemStack;
import net.minecraft.world.item.equipment.Equippable;

/** Turns item stacks into what core's search, rules and tabs work with. */
public final class ItemInfos {
	private ItemInfos() {
	}

	public static ItemInfo info(ItemStack stack, List<String> tooltip) {
		List<String> tags = stack.typeHolder().tags().map(t -> t.location().toString()).toList();
		return new ItemInfo(stack.typeHolder().getRegisteredName(), stack.getHoverName().getString(), tags, tooltip);
	}

	public static ItemInfo info(ItemStack stack) {
		return info(stack, List.of());
	}

	public static Set<ItemFlag> flags(ItemStack stack) {
		Set<ItemFlag> flags = EnumSet.noneOf(ItemFlag.class);
		var h = stack.typeHolder();
		// only items that place "their" block (oak_planks -> oak_planks), not carrots, redstone, string...
		if (stack.getItem() instanceof BlockItem block && net.minecraft.core.registries.BuiltInRegistries.BLOCK
				.getKey(block.getBlock()).toString().equals(h.getRegisteredName())) {
			flags.add(ItemFlag.BLOCK);
		}
		if (h.is(ItemTags.PICKAXES) || h.is(ItemTags.AXES) || h.is(ItemTags.SHOVELS) || h.is(ItemTags.HOES)
				|| stack.has(DataComponents.TOOL) && !h.is(ItemTags.SWORDS)) {
			flags.add(ItemFlag.TOOL);
		}
		if (h.is(ItemTags.SWORDS) || h.is(ItemTags.AXES) || h.is(ItemTags.SPEARS) || h.is(ItemTags.MACE_ENCHANTABLE)
				|| h.is(ItemTags.TRIDENT_ENCHANTABLE) || h.is(ItemTags.BOW_ENCHANTABLE)
				|| h.is(ItemTags.CROSSBOW_ENCHANTABLE)) {
			flags.add(ItemFlag.WEAPON);
		}
		Equippable eq = stack.get(DataComponents.EQUIPPABLE);
		if (eq != null && eq.slot().getType() == EquipmentSlot.Type.HUMANOID_ARMOR) {
			flags.add(ItemFlag.ARMOR);
		}
		if (stack.has(DataComponents.FOOD) || stack.has(DataComponents.POTION_CONTENTS)
				|| stack.has(DataComponents.CONSUMABLE)) {
			flags.add(ItemFlag.FOOD);
		}
		if (stack.has(DataComponents.STORED_ENCHANTMENTS)) {
			flags.add(ItemFlag.BOOK);
		}
		return flags;
	}
}
