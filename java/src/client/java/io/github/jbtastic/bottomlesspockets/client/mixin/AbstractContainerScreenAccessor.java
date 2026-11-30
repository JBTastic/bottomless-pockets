package io.github.jbtastic.bottomlesspockets.client.mixin;

import net.minecraft.client.gui.screens.inventory.AbstractContainerScreen;
import net.minecraft.world.inventory.Slot;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.gen.Accessor;
import org.spongepowered.asm.mixin.gen.Invoker;

/** Position and size of a container screen, and the slot under the mouse. */
@Mixin(AbstractContainerScreen.class)
public interface AbstractContainerScreenAccessor {
	@Accessor("leftPos")
	int bottomlessPockets$leftPos();

	@Accessor("topPos")
	int bottomlessPockets$topPos();

	@Accessor("imageWidth")
	int bottomlessPockets$imageWidth();

	@Accessor("imageHeight")
	int bottomlessPockets$imageHeight();

	@Accessor("hoveredSlot")
	Slot bottomlessPockets$hoveredSlot();

	@Invoker("getHoveredSlot")
	Slot bottomlessPockets$slotAt(double x, double y);
}
