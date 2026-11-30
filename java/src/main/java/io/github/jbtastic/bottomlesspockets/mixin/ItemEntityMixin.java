package io.github.jbtastic.bottomlesspockets.mixin;

import com.llamalad7.mixinextras.injector.wrapoperation.Operation;
import com.llamalad7.mixinextras.injector.wrapoperation.WrapOperation;
import io.github.jbtastic.bottomlesspockets.pocket.PocketActions;
import net.minecraft.server.level.ServerPlayer;
import net.minecraft.world.entity.item.ItemEntity;
import net.minecraft.world.entity.player.Inventory;
import net.minecraft.world.item.ItemStack;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;

/**
 * Auto-store when picking up an item: items the rules select go into the infinite inventory
 * instead of the vanilla one; what does not fit into a full inventory is stored too (config).
 * Vanilla then counts the pickup as usual (animation, statistics, entity removed when empty).
 */
@Mixin(ItemEntity.class)
abstract class ItemEntityMixin {
	@WrapOperation(method = "playerTouch", at = @At(value = "INVOKE",
			target = "Lnet/minecraft/world/entity/player/Inventory;add(Lnet/minecraft/world/item/ItemStack;)Z"))
	private boolean bottomlessPockets$autoStore(Inventory inventory, ItemStack stack, Operation<Boolean> original) {
		if (!(inventory.player instanceof ServerPlayer player)) {
			return original.call(inventory, stack);
		}
		int before = stack.getCount();
		PocketActions.autoStore(player, stack, false);
		if (stack.isEmpty()) {
			return true;
		}
		boolean added = original.call(inventory, stack);
		if (!stack.isEmpty()) {
			PocketActions.autoStore(player, stack, true);
		}
		return added || stack.getCount() < before;
	}
}
