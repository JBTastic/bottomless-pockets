package de.jbtastic.bottomlesspockets.gametest;

import dev.isxander.yacl3.gui.YACLScreen;
import net.fabricmc.fabric.api.client.gametest.v1.FabricClientGameTest;
import net.fabricmc.fabric.api.client.gametest.v1.context.ClientGameTestContext;
import net.fabricmc.fabric.api.client.gametest.v1.context.TestSingleplayerContext;
import net.minecraft.client.gui.screens.Screen;

/** /bottomlesspockets menu opens the config screen (server command, also without Mod Menu). */
@SuppressWarnings("UnstableApiUsage")
public class MenuCommandClientGameTest implements FabricClientGameTest {
	@Override
	public void runTest(ClientGameTestContext context) {
		try (TestSingleplayerContext world = context.worldBuilder().create()) {
			world.getConnection().waitForChunksRender();
			context.runOnClient(mc -> mc.player.connection.sendCommand("bottomlesspockets menu"));
			context.waitTicks(5);
			Screen screen = context.computeOnClient(mc -> mc.gui.screen());
			if (!(screen instanceof YACLScreen)) {
				throw new AssertionError("/bottomlesspockets menu opens the config, open screen is: " + screen);
			}
			context.takeScreenshot("bottomless-pockets-menu-command");
			context.setScreen(() -> null);
		}
	}
}
