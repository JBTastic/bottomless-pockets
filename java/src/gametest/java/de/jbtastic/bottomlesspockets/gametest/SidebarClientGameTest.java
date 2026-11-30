package de.jbtastic.bottomlesspockets.gametest;

import com.mojang.blaze3d.platform.InputConstants;
import de.jbtastic.bottomlesspockets.client.ClientPockets;
import de.jbtastic.bottomlesspockets.client.Sidebar;
import de.jbtastic.bottomlesspockets.pocket.ItemKey;
import de.jbtastic.bottomlesspockets.pocket.PocketManager;
import net.fabricmc.fabric.api.client.gametest.v1.FabricClientGameTest;
import net.fabricmc.fabric.api.client.gametest.v1.context.ClientGameTestContext;
import net.fabricmc.fabric.api.client.gametest.v1.context.TestSingleplayerContext;
import net.minecraft.client.gui.screens.inventory.AbstractContainerScreen;
import net.minecraft.client.gui.screens.inventory.InventoryScreen;
import net.minecraft.server.MinecraftServer;
import net.minecraft.server.level.ServerPlayer;
import net.minecraft.world.item.ItemStack;
import net.minecraft.world.item.Items;

/**
 * End to end in the real client: the sidebar shows the stored items next to the inventory,
 * a click takes a stack, the search filters, Ctrl+click stores a slot.
 */
@SuppressWarnings("UnstableApiUsage")
public class SidebarClientGameTest implements FabricClientGameTest {
	private static void check(boolean condition, String message) {
		if (!condition) {
			throw new AssertionError(message);
		}
	}

	private static ServerPlayer player(MinecraftServer server) {
		return server.getPlayerList().getPlayers().getFirst();
	}

	private static long stored(TestSingleplayerContext world, net.minecraft.world.item.Item item) {
		return world.getServer().computeOnServer(
				s -> PocketManager.get(player(s)).storage().amount(ItemKey.of(new ItemStack(item))));
	}

	private static void click(ClientGameTestContext context, int[] gui, int button) {
		double scale = context.computeOnClient(mc -> mc.getWindow().getGuiScale());
		context.getInput().setCursorPos(gui[0] * scale, gui[1] * scale);
		context.getInput().pressMouse(button);
		context.waitTicks(3);
	}

	@Override
	public void runTest(ClientGameTestContext context) {
		try (TestSingleplayerContext world = context.worldBuilder().create()) {
			world.getConnection().waitForChunksRender();
			world.getServer().runCommand("gamemode survival @a");
			world.getServer().runOnServer(s -> {
				ServerPlayer p = player(s);
				var storage = PocketManager.get(p).storage();
				storage.clear();
				storage.insert(ItemKey.of(new ItemStack(Items.DIRT)), 5000);
				storage.insert(ItemKey.of(new ItemStack(Items.OAK_PLANKS)), 1234);
				storage.insert(ItemKey.of(new ItemStack(Items.DIAMOND_SWORD)), 3);
				storage.insert(ItemKey.of(new ItemStack(Items.APPLE)), 42);
				storage.insert(ItemKey.of(new ItemStack(Items.COBBLESTONE)), 1_500_000);
				storage.insert(ItemKey.of(new ItemStack(Items.TORCH)), 640);
				PocketManager.markSync(p);
			});
			context.waitTicks(5);
			check(context.computeOnClient(mc -> ClientPockets.last() != null && ClientPockets.last().entries().size() == 6),
					"client knows the 6 stored items");

			context.setScreen(() -> new InventoryScreen(context.computeOnClient(mc -> mc.player)));
			context.waitTicks(10);
			AbstractContainerScreen<?> screen = context.computeOnClient(mc -> (AbstractContainerScreen<?>) mc.gui.screen());
			int[] first = context.computeOnClient(mc -> Sidebar.cellCenter(screen, 0));
			check(first != null, "sidebar has room next to the inventory");
			context.takeScreenshot("bottomless-pockets-sidebar");

			// Sorted by amount: cobblestone first. Left click takes a stack onto the cursor.
			click(context, first, InputConstants.MOUSE_BUTTON_LEFT);
			check(stored(world, Items.COBBLESTONE) == 1_500_000 - 64, "left click took one stack");
			// Click again over the grid with the stack on the cursor: stores it back.
			click(context, first, InputConstants.MOUSE_BUTTON_LEFT);
			check(stored(world, Items.COBBLESTONE) == 1_500_000, "clicking with an item stores it");

			// Search
			click(context, context.computeOnClient(mc -> Sidebar.searchCenter(screen)), InputConstants.MOUSE_BUTTON_LEFT);
			context.getInput().typeChars("plank");
			context.waitTicks(3);
			context.takeScreenshot("bottomless-pockets-search");
			context.getInput().typeChars("e");
			context.waitTicks(2);
			context.getInput().pressKey(InputConstants.KEY_BACKSPACE);
			context.waitTicks(2);
			check(context.computeOnClient(mc -> mc.gui.screen() == screen), "typing 'e' in the search field does not close the inventory");
			click(context, first, InputConstants.MOUSE_BUTTON_RIGHT);
			check(stored(world, Items.OAK_PLANKS) == 1234 - 32, "right click on the only match takes half a stack");
			click(context, first, InputConstants.MOUSE_BUTTON_LEFT);

			// The drop key over an entry throws one, Ctrl+drop a stack; typing it in the search does not
			long torches = stored(world, Items.TORCH);
			double scale = context.computeOnClient(mc -> mc.getWindow().getGuiScale());
			click(context, context.computeOnClient(mc -> Sidebar.searchCenter(screen)), InputConstants.MOUSE_BUTTON_LEFT);
			context.getInput().pressKey(InputConstants.KEY_END);
			for (int i = 0; i < 10; i++) {
				context.getInput().pressKey(InputConstants.KEY_BACKSPACE);
			}
			context.getInput().typeChars("torch");
			context.waitTicks(3);
			// still focused, over the only match: Q is a letter
			context.getInput().setCursorPos(first[0] * scale, first[1] * scale);
			// a key press and its character, as the window sends them
			context.getInput().pressKey(InputConstants.KEY_Q);
			context.getInput().typeChars("q");
			context.waitTicks(3);
			check(stored(world, Items.TORCH) == torches, "Q in the search field throws nothing");
			check(context.computeOnClient(mc -> Sidebar.query()).equals("torchq"), "Q in the search field types q");
			context.getInput().pressKey(InputConstants.KEY_BACKSPACE);
			context.getInput().pressKey(InputConstants.KEY_ESCAPE);
			context.waitTicks(2);
			check(context.computeOnClient(mc -> mc.gui.screen() == screen), "Escape only left the search field");
			context.getInput().setCursorPos(first[0] * scale, first[1] * scale);
			context.getInput().pressKey(InputConstants.KEY_Q);
			context.waitTicks(5);
			check(stored(world, Items.TORCH) == torches - 1, "Q over an entry throws one, now " + stored(world, Items.TORCH));
			context.getInput().holdControl();
			context.getInput().pressKey(InputConstants.KEY_Q);
			context.getInput().releaseControl();
			context.waitTicks(5);
			check(stored(world, Items.TORCH) == torches - 1 - 64, "Ctrl+Q over an entry throws a stack, now " + stored(world, Items.TORCH));
			check(context.computeOnClient(mc -> mc.gui.screen() == screen), "the drop key keeps the screen open");
			int thrown = world.getServer().computeOnServer(s -> {
				ServerPlayer p = player(s);
				return p.level().getEntitiesOfClass(net.minecraft.world.entity.item.ItemEntity.class,
						p.getBoundingBox().inflate(8), e -> e.getItem().is(Items.TORCH))
						.stream().mapToInt(e -> e.getItem().getCount()).sum();
			});
			check(thrown == 65, "65 torches lie in the world, were " + thrown);
			world.getServer().runOnServer(s -> {
				ServerPlayer p = player(s);
				p.level().getEntitiesOfClass(net.minecraft.world.entity.item.ItemEntity.class, p.getBoundingBox().inflate(8))
						.forEach(net.minecraft.world.entity.Entity::discard);
			});
			click(context, context.computeOnClient(mc -> Sidebar.searchCenter(screen)), InputConstants.MOUSE_BUTTON_LEFT);
			for (int i = 0; i < 10; i++) {
				context.getInput().pressKey(InputConstants.KEY_BACKSPACE);
			}
			context.getInput().pressKey(InputConstants.KEY_ESCAPE);
			context.waitTicks(2);

			// Ctrl+click on a hotbar slot stores its stack
			world.getServer().runOnServer(s -> player(s).getInventory().setItem(0, new ItemStack(Items.GRAVEL, 20)));
			context.waitTicks(3);
			int[] hotbar = context.computeOnClient(mc -> {
				var a = (de.jbtastic.bottomlesspockets.client.mixin.AbstractContainerScreenAccessor) screen;
				return new int[] {a.bottomlessPockets$leftPos() + 8 + 8, a.bottomlessPockets$topPos() + 142 + 8};
			});
			context.getInput().holdControl();
			click(context, hotbar, InputConstants.MOUSE_BUTTON_LEFT);
			context.getInput().releaseControl();
			check(stored(world, Items.GRAVEL) == 20, "Ctrl+click stored the slot, was " + stored(world, Items.GRAVEL));

			// Auto-store tab: an item put in becomes a rule, the player keeps it; typed rules with Enter
			world.getServer().runOnServer(s -> {
				ServerPlayer p = player(s);
				var d = PocketManager.get(p);
				d.setRules(de.jbtastic.bottomlesspockets.core.RuleList.EMPTY_WHITELIST);
				d.setView(d.sort(), d.reversed(), de.jbtastic.bottomlesspockets.core.Tab.AUTO_STORE);
				p.containerMenu.setCarried(new ItemStack(Items.OAK_LOG, 3));
				p.containerMenu.broadcastChanges();
				PocketManager.markSync(p);
			});
			context.waitTicks(5);
			click(context, first, InputConstants.MOUSE_BUTTON_LEFT);
			check(world.getServer().computeOnServer(s -> PocketManager.get(player(s)).rules().texts())
					.equals(java.util.List.of("minecraft:oak_log")), "ghost item became a rule");
			check(world.getServer().computeOnServer(s -> player(s).containerMenu.getCarried().getCount()) == 3,
					"player keeps the ghost item");
			world.getServer().runOnServer(s -> {
				ServerPlayer p = player(s);
				p.getInventory().add(p.containerMenu.getCarried());
				p.containerMenu.setCarried(ItemStack.EMPTY);
				p.containerMenu.broadcastChanges();
			});
			context.waitTicks(3);
			click(context, context.computeOnClient(mc -> Sidebar.searchCenter(screen)), InputConstants.MOUSE_BUTTON_LEFT);
			context.getInput().pressKey(InputConstants.KEY_END);
			for (int i = 0; i < 10; i++) {
				context.getInput().pressKey(InputConstants.KEY_BACKSPACE);
			}
			context.getInput().typeChars("*_planks");
			context.getInput().pressKey(InputConstants.KEY_RETURN);
			context.getInput().typeChars("!oak_planks");
			context.getInput().pressKey(InputConstants.KEY_RETURN);
			context.waitTicks(5);
			check(world.getServer().computeOnServer(s -> PocketManager.get(player(s)).rules().texts())
					.equals(java.util.List.of("minecraft:oak_log", "*_planks", "!oak_planks")),
					"typed rules added: " + world.getServer().computeOnServer(s -> PocketManager.get(player(s)).rules().texts()));
			context.takeScreenshot("bottomless-pockets-auto-store");
			context.setScreen(() -> null);
		}
	}
}
