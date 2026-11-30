package io.github.jbtastic.bottomlesspockets.client;

import io.github.jbtastic.bottomlesspockets.network.Payloads;
import net.fabricmc.api.ClientModInitializer;
import net.fabricmc.fabric.api.client.networking.v1.ClientPlayConnectionEvents;
import net.fabricmc.fabric.api.client.networking.v1.ClientPlayNetworking;

public class BottomlessPocketsClient implements ClientModInitializer {
	@Override
	public void onInitializeClient() {
		ClientPlayNetworking.registerGlobalReceiver(Payloads.Sync.TYPE, (p, ctx) -> ClientPockets.update(p));
		ClientPlayConnectionEvents.DISCONNECT.register((handler, client) -> ClientPockets.clear());
	}
}
