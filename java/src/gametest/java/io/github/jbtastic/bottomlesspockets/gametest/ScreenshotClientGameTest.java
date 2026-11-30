package io.github.jbtastic.bottomlesspockets.gametest;

import io.github.jbtastic.bottomlesspockets.client.ConfigScreens;
import io.github.jbtastic.bottomlesspockets.core.RuleList;
import io.github.jbtastic.bottomlesspockets.core.SortOrder;
import io.github.jbtastic.bottomlesspockets.core.Tab;
import io.github.jbtastic.bottomlesspockets.pocket.ItemKey;
import io.github.jbtastic.bottomlesspockets.pocket.PocketData;
import io.github.jbtastic.bottomlesspockets.pocket.PocketManager;
import java.nio.file.Path;
import net.fabricmc.fabric.api.client.gametest.v1.FabricClientGameTest;
import net.fabricmc.fabric.api.client.gametest.v1.context.ClientGameTestContext;
import net.fabricmc.fabric.api.client.gametest.v1.context.TestSingleplayerContext;
import net.fabricmc.fabric.api.client.gametest.v1.screenshot.TestScreenshotOptions;
import net.minecraft.core.BlockPos;
import net.minecraft.resources.ResourceKey;
import net.minecraft.server.MinecraftServer;
import net.minecraft.server.level.ServerLevel;
import net.minecraft.server.level.ServerPlayer;
import net.minecraft.world.entity.item.ItemEntity;
import net.minecraft.world.item.Item;
import net.minecraft.world.item.ItemStack;
import net.minecraft.world.item.Items;
import net.minecraft.world.level.biome.Biome;
import net.minecraft.world.level.biome.Biomes;
import net.minecraft.world.level.block.Blocks;
import net.minecraft.world.level.block.entity.ChestBlockEntity;
import net.minecraft.world.level.levelgen.Heightmap;

/**
 * Screenshots for the README (not a real test). Only runs when the environment variable
 * {@code BP_SCREENSHOTS} names an output folder:
 *
 * <pre>BP_SCREENSHOTS=$PWD/../docs/images xvfb-run -a -s "-screen 0 1280x720x24" ./gradlew runClientGameTest</pre>
 */
@SuppressWarnings("UnstableApiUsage")
public class ScreenshotClientGameTest implements FabricClientGameTest {
	private static final int WIDTH = 1280;
	private static final int HEIGHT = 720;
	private static final Item[] STOCK = {Items.COBBLESTONE, Items.DIRT, Items.OAK_LOG, Items.OAK_PLANKS,
			Items.SPRUCE_PLANKS, Items.CHERRY_PLANKS, Items.STONE_BRICKS, Items.GLASS, Items.TORCH, Items.IRON_INGOT,
			Items.GOLD_INGOT, Items.DIAMOND, Items.REDSTONE, Items.COAL, Items.BREAD, Items.APPLE, Items.ARROW,
			Items.STRING, Items.BONE, Items.GUNPOWDER, Items.SAND, Items.GRAVEL, Items.ANDESITE, Items.DEEPSLATE,
			Items.COPPER_INGOT, Items.EMERALD, Items.LAPIS_LAZULI, Items.QUARTZ, Items.SLIME_BALL, Items.ENDER_PEARL,
			Items.DIAMOND_PICKAXE, Items.IRON_SWORD, Items.BOW, Items.SHIELD, Items.IRON_CHESTPLATE, Items.GOLDEN_CARROT,
			Items.CHERRY_SAPLING, Items.WHEAT, Items.CARROT, Items.POTATO};

	private static ServerPlayer player(MinecraftServer server) {
		return server.getPlayerList().getPlayers().getFirst();
	}

	private static void shot(ClientGameTestContext context, Path dir, String name) {
		context.takeScreenshot(TestScreenshotOptions.of(name).disableCounterPrefix().withDestinationDir(dir));
	}

	/** Finds a nice spot (cherry grove, else meadow, else spawn) and returns x, surface y, z. */
	private static int[] spot(MinecraftServer server) {
		ServerLevel level = server.overworld();
		BlockPos origin = level.getRespawnData().pos();
		for (ResourceKey<Biome> biome : java.util.List.of(Biomes.CHERRY_GROVE, Biomes.MEADOW, Biomes.FLOWER_FOREST)) {
			var found = level.findClosestBiome3d(h -> h.is(biome), origin, 3000, 32, 64);
			if (found != null) {
				BlockPos p = found.getFirst();
				level.getChunk(p.getX() >> 4, p.getZ() >> 4);
				return new int[] {p.getX(), level.getHeight(Heightmap.Types.MOTION_BLOCKING, p.getX(), p.getZ()), p.getZ()};
			}
		}
		level.getChunk(origin.getX() >> 4, origin.getZ() >> 4);
		return new int[] {origin.getX(), level.getHeight(Heightmap.Types.MOTION_BLOCKING, origin.getX(), origin.getZ()),
				origin.getZ()};
	}

	@Override
	public void runTest(ClientGameTestContext context) {
		String out = System.getenv("BP_SCREENSHOTS");
		if (out == null || out.isBlank()) {
			return;
		}
		Path dir = Path.of(out).toAbsolutePath();
		context.runOnClient(mc -> {
			mc.options.renderDistance().set(8);
			mc.options.guiScale().set(3);
			mc.getWindow().setWindowed(WIDTH, HEIGHT);
		});
		context.waitTicks(20);
		try (TestSingleplayerContext world = context.worldBuilder().setUseConsistentSettings(false)
				.adjustSettings(s -> s.setSeed("borrowed-wings")).create()) {
			for (String c : new String[] {"gamemode survival @a", "time set 1000", "weather clear",
					"gamerule advance_time false", "gamerule advance_weather false", "gamerule spawn_mobs false"}) {
				world.getServer().runCommand(c);
			}
			int[] p = world.getServer().computeOnServer(ScreenshotClientGameTest::spot);
			world.getServer().runCommand("tp @a " + p[0] + " " + p[1] + " " + p[2] + " 150 25");
			world.getServer().runOnServer(s -> {
				ServerPlayer pl = player(s);
				PocketData d = PocketManager.get(pl);
				d.storage().clear();
				long amount = 3;
				for (Item item : STOCK) {
					d.storage().insert(ItemKey.of(new ItemStack(item)), amount);
					amount = amount * 37 % 100_003 + 5;
				}
				d.storage().insert(ItemKey.of(new ItemStack(Items.COBBLESTONE)), 1_284_000);
				d.setRules(RuleList.EMPTY_WHITELIST);
				d.addRule("*_planks");
				d.addRule("!cherry_planks");
				d.addRule("#minecraft:logs");
				d.addRule("minecraft:cobblestone");
				d.addRule("@create");
				d.setView(SortOrder.AMOUNT, false, Tab.ALL);
				pl.getInventory().setItem(0, new ItemStack(Items.DIAMOND_PICKAXE));
				pl.getInventory().setItem(1, new ItemStack(Items.TORCH, 48));
				pl.getInventory().setItem(2, new ItemStack(Items.BREAD, 12));
				pl.getInventory().setItem(10, new ItemStack(Items.OAK_LOG, 23));
				pl.getInventory().setItem(14, new ItemStack(Items.REDSTONE, 40));
				ServerLevel level = s.overworld();
				BlockPos chest = pl.blockPosition().relative(pl.getDirection(), 2);
				level.setBlockAndUpdate(chest, Blocks.CHEST.defaultBlockState());
				if (level.getBlockEntity(chest) instanceof ChestBlockEntity be) {
					be.setItem(0, new ItemStack(Items.IRON_INGOT, 31));
					be.setItem(4, new ItemStack(Items.GOLD_INGOT, 9));
					be.setItem(13, new ItemStack(Items.SPRUCE_PLANKS, 64));
					be.setItem(20, new ItemStack(Items.APPLE, 5));
					pl.openMenu(be);
				}
				PocketManager.markSync(pl);
			});
			context.waitTicks(500);
			// hide JEI's item list (Ctrl+O) so the pictures show only this mod
			context.getInput().holdControl();
			context.getInput().pressKey(com.mojang.blaze3d.platform.InputConstants.KEY_O);
			context.getInput().releaseControl();
			context.waitTicks(5);
			shot(context, dir, "sidebar");

			world.getServer().runOnServer(s -> {
				PocketData d = PocketManager.get(player(s));
				d.setView(SortOrder.NAME, false, Tab.BLOCKS);
				PocketManager.markSync(player(s));
			});
			context.waitTicks(10);
			shot(context, dir, "tab-blocks");

			world.getServer().runOnServer(s -> {
				PocketData d = PocketManager.get(player(s));
				d.setView(SortOrder.AMOUNT, false, Tab.AUTO_STORE);
				PocketManager.markSync(player(s));
			});
			context.waitTicks(10);
			shot(context, dir, "auto-store");

			// Notices: close the chest, drop planks and cobblestone at the player's feet
			world.getServer().runOnServer(s -> {
				ServerPlayer pl = player(s);
				pl.closeContainer();
				PocketManager.get(pl).setView(SortOrder.AMOUNT, false, Tab.ALL);
				for (Item item : new Item[] {Items.OAK_PLANKS, Items.COBBLESTONE, Items.SPRUCE_LOG, Items.BIRCH_PLANKS}) {
					ItemEntity e = new ItemEntity(pl.level(), pl.getX(), pl.getY(), pl.getZ(), new ItemStack(item, 24));
					e.setNoPickUpDelay();
					pl.level().addFreshEntity(e);
				}
			});
			context.waitTicks(15);
			shot(context, dir, "notices");

			context.setScreen(() -> ConfigScreens.create(null));
			context.waitTicks(20);
			shot(context, dir, "config");
			context.setScreen(() -> null);
		}
	}
}
