package de.jbtastic.bottomlesspockets.gametest;

import de.jbtastic.bottomlesspockets.config.ConfigManager;
import de.jbtastic.bottomlesspockets.core.PocketsConfig;
import de.jbtastic.bottomlesspockets.pocket.ItemKey;
import de.jbtastic.bottomlesspockets.pocket.PocketActions;
import de.jbtastic.bottomlesspockets.pocket.PocketData;
import de.jbtastic.bottomlesspockets.pocket.PocketManager;
import java.util.List;
import net.fabricmc.fabric.api.gametest.v1.GameTest;
import net.minecraft.core.component.DataComponents;
import net.minecraft.gametest.framework.GameTestHelper;
import net.minecraft.network.chat.Component;
import net.minecraft.server.level.ServerPlayer;
import net.minecraft.world.entity.item.ItemEntity;
import net.minecraft.world.item.ItemStack;
import net.minecraft.world.item.Items;

/** Server behavior of the infinite inventory with a real world and a mock player. */
public class PocketGameTest {
	private static ServerPlayer player(GameTestHelper helper) {
		ServerPlayer p = helper.makeMockServerPlayerInLevel();
		// the mock player is in creative, where a full inventory deletes picked-up items
		p.setGameMode(net.minecraft.world.level.GameType.SURVIVAL);
		PocketManager.get(p).storage().clear();
		PocketManager.get(p).setRules(de.jbtastic.bottomlesspockets.core.RuleList.EMPTY_WHITELIST);
		PocketManager.get(p).setAutoStore(true);
		p.getInventory().clearContent();
		return p;
	}

	private static long amount(ServerPlayer p, ItemStack stack) {
		return PocketManager.get(p).storage().amount(ItemKey.of(stack));
	}

	@GameTest
	public void storedItemsSurviveARestart(GameTestHelper helper) {
		ServerPlayer p = player(helper);
		ItemStack dirt = new ItemStack(Items.DIRT, 64);
		ItemStack named = new ItemStack(Items.DIRT, 3);
		named.set(DataComponents.CUSTOM_NAME, Component.literal("Best Dirt"));
		ItemStack namedKey = named.copyWithCount(1);
		PocketActions.store(p, dirt);
		PocketActions.store(p, named);
		helper.assertTrue(dirt.isEmpty(), "stack is used up");
		PocketManager.get(p).addRule("#minecraft:logs");
		PocketManager.unload(p.level().getServer(), p.getUUID());
		helper.assertValueEqual(amount(p, new ItemStack(Items.DIRT)), 64L, "plain dirt after reload");
		helper.assertValueEqual(amount(p, namedKey), 3L, "renamed dirt is its own kind");
		helper.assertValueEqual(PocketManager.get(p).rules().texts(), List.of("#minecraft:logs"), "rules after reload");
		helper.succeed();
	}

	@GameTest
	public void takeOntoCursorAndIntoInventory(GameTestHelper helper) {
		ServerPlayer p = player(helper);
		PocketManager.get(p).storage().insert(ItemKey.of(new ItemStack(Items.STONE)), 100);
		PocketActions.take(p, new ItemStack(Items.STONE), false);
		helper.assertValueEqual(p.containerMenu.getCarried().getCount(), 64, "left click: one stack");
		helper.assertValueEqual(amount(p, new ItemStack(Items.STONE)), 36L, "rest stays stored");
		PocketActions.take(p, new ItemStack(Items.DIRT), false);
		helper.assertValueEqual(p.containerMenu.getCarried().getItem(), Items.STONE, "other item: cursor unchanged");
		PocketActions.storeCarried(p);
		helper.assertTrue(p.containerMenu.getCarried().isEmpty(), "stored back from the cursor");
		PocketActions.take(p, new ItemStack(Items.STONE), true);
		helper.assertValueEqual(p.containerMenu.getCarried().getCount(), 32, "right click: half a stack");
		PocketActions.storeCarried(p);
		PocketActions.takeToInventory(p, new ItemStack(Items.STONE));
		helper.assertValueEqual(p.getInventory().countItem(Items.STONE), 64, "shift click: into the inventory");
		helper.assertValueEqual(amount(p, new ItemStack(Items.STONE)), 36L, "rest stays stored");
		helper.succeed();
	}

	@GameTest
	public void dropThrowsOneOrAStackFromThePlayer(GameTestHelper helper) {
		ServerPlayer p = player(helper);
		ItemStack pearl = new ItemStack(Items.ENDER_PEARL);
		PocketManager.get(p).storage().insert(ItemKey.of(pearl), 20);
		ItemEntity one = PocketActions.drop(p, pearl, 1);
		helper.assertValueEqual(one.getItem().getCount(), 1, "Q: one");
		helper.assertValueEqual(amount(p, pearl), 19L, "one less stored");
		ItemEntity stack = PocketActions.drop(p, pearl, 64);
		helper.assertValueEqual(stack.getItem().getCount(), 16, "Ctrl+Q: at most the item's stack size");
		ItemEntity rest = PocketActions.drop(p, pearl, 64);
		helper.assertValueEqual(rest.getItem().getCount(), 3, "Ctrl+Q: what is left");
		helper.assertTrue(PocketActions.drop(p, pearl, 1) == null, "nothing stored: nothing thrown");
		PocketManager.get(p).storage().insert(ItemKey.of(pearl), 5);
		helper.assertTrue(PocketActions.drop(p, pearl, 0) == null, "no amount: nothing");
		helper.assertValueEqual(amount(p, pearl), 5L, "only what was thrown left the storage");
		for (ItemEntity e : List.of(one, stack, rest)) {
			helper.assertTrue(p.equals(e.getOwner()), "thrown by the player");
			helper.assertTrue(e.getDeltaMovement().horizontalDistanceSqr() > 0, "thrown, not dropped at the feet");
			e.discard();
		}
		helper.assertValueEqual(p.getInventory().countItem(Items.ENDER_PEARL), 0, "nothing went into the inventory");
		helper.succeed();
	}

	@GameTest
	public void neverStoresFromResultSlots(GameTestHelper helper) {
		ServerPlayer p = player(helper);
		// inventory menu: slot 0 = crafting result, 36 = first hotbar slot
		p.inventoryMenu.slots.get(0).set(new ItemStack(Items.CRAFTING_TABLE));
		PocketActions.storeSlot(p, 0);
		helper.assertValueEqual(amount(p, new ItemStack(Items.CRAFTING_TABLE)), 0L, "result slot refused");
		p.getInventory().setItem(0, new ItemStack(Items.OAK_PLANKS, 20));
		PocketActions.storeSlot(p, 36);
		helper.assertValueEqual(amount(p, new ItemStack(Items.OAK_PLANKS)), 20L, "normal slot stored");
		helper.assertTrue(p.getInventory().getItem(0).isEmpty(), "slot emptied");
		PocketActions.storeSlot(p, 9999);
		helper.succeed();
	}

	@GameTest
	public void storeMatchingCollectsAllStacks(GameTestHelper helper) {
		ServerPlayer p = player(helper);
		p.getInventory().setItem(0, new ItemStack(Items.COBBLESTONE, 64));
		p.getInventory().setItem(5, new ItemStack(Items.COBBLESTONE, 10));
		p.getInventory().setItem(20, new ItemStack(Items.COBBLESTONE, 1));
		p.getInventory().setItem(21, new ItemStack(Items.DIRT, 1));
		PocketActions.storeMatching(p, 36);
		helper.assertValueEqual(amount(p, new ItemStack(Items.COBBLESTONE)), 75L, "all cobblestone");
		helper.assertValueEqual(p.getInventory().countItem(Items.DIRT), 1, "other items stay");
		helper.succeed();
	}

	@GameTest
	public void autoStoreOnPickupByRules(GameTestHelper helper) {
		ServerPlayer p = player(helper);
		PocketManager.get(p).addRule("*_planks");
		ItemEntity planks = new ItemEntity(helper.getLevel(), p.getX(), p.getY(), p.getZ(),
				new ItemStack(Items.SPRUCE_PLANKS, 16));
		ItemEntity dirt = new ItemEntity(helper.getLevel(), p.getX(), p.getY(), p.getZ(), new ItemStack(Items.DIRT, 5));
		helper.getLevel().addFreshEntity(planks);
		helper.getLevel().addFreshEntity(dirt);
		planks.setNoPickUpDelay();
		dirt.setNoPickUpDelay();
		planks.playerTouch(p);
		dirt.playerTouch(p);
		helper.assertValueEqual(amount(p, new ItemStack(Items.SPRUCE_PLANKS)), 16L, "planks auto-stored");
		helper.assertValueEqual(p.getInventory().countItem(Items.SPRUCE_PLANKS), 0, "not in the inventory");
		helper.assertTrue(planks.isRemoved(), "item entity picked up");
		helper.assertValueEqual(p.getInventory().countItem(Items.DIRT), 5, "dirt: vanilla pickup");
		PocketManager.get(p).setAutoStore(false);
		ItemEntity more = new ItemEntity(helper.getLevel(), p.getX(), p.getY(), p.getZ(),
				new ItemStack(Items.OAK_PLANKS, 4));
		helper.getLevel().addFreshEntity(more);
		more.setNoPickUpDelay();
		more.playerTouch(p);
		helper.assertValueEqual(p.getInventory().countItem(Items.OAK_PLANKS), 4, "auto-store off: inventory");
		helper.succeed();
	}

	@GameTest
	public void fullInventoryStoresEverything(GameTestHelper helper) {
		ServerPlayer p = player(helper);
		for (int i = 0; i < 36; i++) {
			p.getInventory().setItem(i, new ItemStack(Items.STONE, 64));
		}
		ItemEntity dirt = new ItemEntity(helper.getLevel(), p.getX(), p.getY(), p.getZ(), new ItemStack(Items.DIRT, 7));
		helper.getLevel().addFreshEntity(dirt);
		dirt.setNoPickUpDelay();
		dirt.playerTouch(p);
		helper.assertValueEqual(amount(p, new ItemStack(Items.DIRT)), 7L, "stored because the inventory is full");
		helper.assertTrue(dirt.isRemoved(), "picked up");
		helper.succeed();
	}

	@GameTest
	public void blacklistAndLimits(GameTestHelper helper) {
		PocketsConfig before = ConfigManager.get();
		try {
			ConfigManager.set(new PocketsConfig(0, 0, List.of("minecraft:bedrock"), true, true,
					before.sidebarSide(), true, before.storeModifier(), List.of()));
			ServerPlayer p = player(helper);
			ItemStack bedrock = new ItemStack(Items.BEDROCK, 5);
			helper.assertValueEqual(PocketActions.store(p, bedrock), 0L, "blacklisted item is refused");
			helper.assertValueEqual(bedrock.getCount(), 5, "stack untouched");
			PocketData limited = new PocketData(10, 0);
			helper.assertValueEqual(limited.storage().insert(ItemKey.of(new ItemStack(Items.DIRT)), 64), 10L,
					"limit per item");
		} finally {
			ConfigManager.set(before);
		}
		helper.succeed();
	}

	@GameTest
	public void tabFlagsFromVanillaData(GameTestHelper helper) {
		java.util.function.Function<net.minecraft.world.item.Item, java.util.Set<de.jbtastic.bottomlesspockets.core.ItemFlag>> f =
				i -> de.jbtastic.bottomlesspockets.pocket.ItemInfos.flags(new ItemStack(i));
		helper.assertValueEqual(f.apply(Items.OAK_PLANKS), java.util.EnumSet.of(de.jbtastic.bottomlesspockets.core.ItemFlag.BLOCK), "planks");
		helper.assertTrue(!f.apply(Items.CARROT).contains(de.jbtastic.bottomlesspockets.core.ItemFlag.BLOCK), "carrot is no block");
		helper.assertTrue(f.apply(Items.CARROT).contains(de.jbtastic.bottomlesspockets.core.ItemFlag.FOOD), "carrot is food");
		helper.assertTrue(!f.apply(Items.REDSTONE).contains(de.jbtastic.bottomlesspockets.core.ItemFlag.BLOCK), "redstone is no block");
		helper.assertTrue(f.apply(Items.DIAMOND_PICKAXE).contains(de.jbtastic.bottomlesspockets.core.ItemFlag.TOOL), "pickaxe");
		helper.assertTrue(f.apply(Items.DIAMOND_SWORD).contains(de.jbtastic.bottomlesspockets.core.ItemFlag.WEAPON), "sword");
		helper.assertTrue(!f.apply(Items.DIAMOND_SWORD).contains(de.jbtastic.bottomlesspockets.core.ItemFlag.TOOL), "sword is no tool");
		helper.assertTrue(f.apply(Items.IRON_CHESTPLATE).contains(de.jbtastic.bottomlesspockets.core.ItemFlag.ARMOR), "chestplate");
		helper.assertTrue(f.apply(Items.POTION).contains(de.jbtastic.bottomlesspockets.core.ItemFlag.FOOD), "potion");
		helper.assertTrue(f.apply(Items.ENCHANTED_BOOK).contains(de.jbtastic.bottomlesspockets.core.ItemFlag.BOOK), "book");
		helper.succeed();
	}
}
