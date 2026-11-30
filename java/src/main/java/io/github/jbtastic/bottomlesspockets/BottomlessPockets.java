package io.github.jbtastic.bottomlesspockets;

import io.github.jbtastic.bottomlesspockets.command.PocketCommands;
import io.github.jbtastic.bottomlesspockets.config.ConfigManager;
import io.github.jbtastic.bottomlesspockets.core.Rule;
import io.github.jbtastic.bottomlesspockets.core.RuleMode;
import io.github.jbtastic.bottomlesspockets.network.Payloads;
import io.github.jbtastic.bottomlesspockets.pocket.PocketActions;
import io.github.jbtastic.bottomlesspockets.pocket.PocketData;
import io.github.jbtastic.bottomlesspockets.pocket.PocketManager;
import net.fabricmc.api.ModInitializer;
import net.fabricmc.fabric.api.networking.v1.ServerPlayNetworking;
import org.slf4j.Logger;
import org.slf4j.LoggerFactory;

public class BottomlessPockets implements ModInitializer {
	public static final String MOD_ID = "bottomless_pockets";
	public static final Logger LOGGER = LoggerFactory.getLogger(MOD_ID);

	@Override
	public void onInitialize() {
		ConfigManager.load();
		Payloads.register();
		PocketManager.register();
		PocketCommands.register();
		ServerPlayNetworking.registerGlobalReceiver(Payloads.ActionRequest.TYPE,
				(payload, context) -> PocketActions.handle(context.player(), payload));
		ServerPlayNetworking.registerGlobalReceiver(Payloads.ViewRequest.TYPE, (payload, context) -> {
			PocketManager.get(context.player()).setView(payload.sort(), payload.reversed(), payload.tab());
			PocketManager.markSync(context.player());
		});
		ServerPlayNetworking.registerGlobalReceiver(Payloads.RuleRequest.TYPE, (payload, context) -> {
			PocketData data = PocketManager.get(context.player());
			switch (payload.op()) {
				case ADD -> {
					if (Rule.isValid(payload.text())) {
						data.addRule(payload.text());
					}
				}
				case REMOVE -> data.removeRule(payload.text());
				case WHITELIST -> data.setMode(RuleMode.WHITELIST);
				case BLACKLIST -> data.setMode(RuleMode.BLACKLIST);
			}
			PocketManager.markSync(context.player());
		});
		LOGGER.info("Bottomless Pockets loaded");
	}
}
