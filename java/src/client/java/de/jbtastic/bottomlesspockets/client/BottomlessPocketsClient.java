package de.jbtastic.bottomlesspockets.client;

import com.mojang.blaze3d.platform.InputConstants;
import de.jbtastic.bottomlesspockets.BottomlessPockets;
import de.jbtastic.bottomlesspockets.network.OpenConfigPayload;
import de.jbtastic.bottomlesspockets.network.Payloads;
import net.fabricmc.api.ClientModInitializer;
import net.fabricmc.fabric.api.client.event.lifecycle.v1.ClientTickEvents;
import net.fabricmc.fabric.api.client.keymapping.v1.KeyMappingHelper;
import net.fabricmc.fabric.api.client.networking.v1.ClientPlayConnectionEvents;
import net.fabricmc.fabric.api.client.networking.v1.ClientPlayNetworking;
import net.fabricmc.fabric.api.client.rendering.v1.hud.HudElementRegistry;
import net.minecraft.client.KeyMapping;
import net.minecraft.client.Minecraft;
import net.minecraft.network.chat.Component;
import net.minecraft.resources.Identifier;
import net.minecraft.world.item.ItemStack;

public class BottomlessPocketsClient implements ClientModInitializer {
	private static KeyMapping toggleAutoStore;

	@Override
	public void onInitializeClient() {
		ClientPlayNetworking.registerGlobalReceiver(Payloads.Sync.TYPE, (p, ctx) -> ClientPockets.update(p));
		ClientPlayNetworking.registerGlobalReceiver(Payloads.Notice.TYPE, (p, ctx) -> NoticeHud.add(p));
		// /bottomlesspockets menu (server command) sends this message; open the screen on the next tick,
		// otherwise the closing chat window would close it again right away.
		ClientPlayNetworking.registerGlobalReceiver(OpenConfigPayload.TYPE, (payload, context) -> {
			Minecraft mc = context.client();
			mc.schedule(() -> mc.gui.setScreen(ConfigScreens.create(null)));
		});
		ClientPlayConnectionEvents.DISCONNECT.register((handler, client) -> ClientPockets.clear());
		Sidebar.register();
		HudElementRegistry.addLast(Identifier.fromNamespaceAndPath(BottomlessPockets.MOD_ID, "notices"),
				NoticeHud::render);
		KeyMapping.Category category = KeyMapping.Category.register(
				Identifier.fromNamespaceAndPath(BottomlessPockets.MOD_ID, "keys"));
		toggleAutoStore = KeyMappingHelper.registerKeyMapping(new KeyMapping("key.bottomless_pockets.toggle_auto_store",
				InputConstants.KEY_P, category));
		ClientTickEvents.END_CLIENT_TICK.register(client -> {
			while (toggleAutoStore.consumeClick()) {
				if (ClientPlayNetworking.canSend(Payloads.ActionRequest.TYPE)) {
					ClientPlayNetworking.send(new Payloads.ActionRequest(Payloads.Action.TOGGLE_AUTO_STORE,
							ItemStack.EMPTY, -1));
					Payloads.Sync s = ClientPockets.last();
					boolean nowOn = s == null || !s.autoStore();
					if (client.player != null) {
						client.player.sendOverlayMessage(Component.translatable(nowOn
								? "bottomless_pockets.auto_store_on" : "bottomless_pockets.auto_store_off"));
					}
				}
			}
		});
	}
}
