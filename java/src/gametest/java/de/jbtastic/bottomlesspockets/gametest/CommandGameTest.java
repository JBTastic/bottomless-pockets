package de.jbtastic.bottomlesspockets.gametest;

import com.mojang.authlib.GameProfile;
import com.mojang.brigadier.exceptions.CommandSyntaxException;
import de.jbtastic.bottomlesspockets.config.ConfigManager;
import de.jbtastic.bottomlesspockets.core.ConfigCodec;
import de.jbtastic.bottomlesspockets.core.PocketsConfig;
import de.jbtastic.bottomlesspockets.core.RuleList;
import de.jbtastic.bottomlesspockets.core.RuleMode;
import de.jbtastic.bottomlesspockets.pocket.ItemKey;
import de.jbtastic.bottomlesspockets.pocket.PocketManager;
import io.netty.channel.embedded.EmbeddedChannel;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.util.UUID;
import net.fabricmc.fabric.api.gametest.v1.GameTest;
import net.minecraft.commands.CommandSourceStack;
import net.minecraft.gametest.framework.GameTestHelper;
import net.minecraft.network.Connection;
import net.minecraft.network.chat.Component;
import net.minecraft.network.protocol.PacketFlow;
import net.minecraft.server.MinecraftServer;
import net.minecraft.server.level.ServerLevel;
import net.minecraft.server.level.ServerPlayer;
import net.minecraft.server.network.CommonListenerCookie;
import net.minecraft.world.inventory.ChestMenu;
import net.minecraft.world.item.ItemStack;
import net.minecraft.world.item.Items;
import net.minecraft.world.level.GameType;

/** The command tree: /pockets for every player, /bottomlesspockets menu and the OP commands. */
public class CommandGameTest {
	private static void check(GameTestHelper helper, boolean condition, String message) {
		helper.assertTrue(condition, Component.literal(message));
	}

	private static int run(GameTestHelper helper, CommandSourceStack source, String command) {
		try {
			return helper.getLevel().getServer().getCommands().getDispatcher().execute(command, source);
		} catch (CommandSyntaxException e) {
			throw new AssertionError("Command failed: /" + command + ": " + e.getMessage(), e);
		}
	}

	private static boolean fails(GameTestHelper helper, CommandSourceStack source, String command) {
		try {
			helper.getLevel().getServer().getCommands().getDispatcher().execute(command, source);
			return false;
		} catch (CommandSyntaxException e) {
			return true;
		}
	}

	/** A player with its own name: the mock players all share one, and selectors need players. */
	private static ServerPlayer player(GameTestHelper helper, String name) {
		ServerLevel level = helper.getLevel();
		MinecraftServer server = level.getServer();
		GameProfile profile = new GameProfile(UUID.randomUUID(), name);
		CommonListenerCookie cookie = CommonListenerCookie.createInitial(profile, false);
		ServerPlayer p = new ServerPlayer(server, level, profile, cookie.clientInformation());
		Connection connection = new Connection(PacketFlow.SERVERBOUND);
		new EmbeddedChannel(connection);
		server.getPlayerList().placeNewPlayer(connection, p, cookie);
		p.setGameMode(GameType.SURVIVAL);
		PocketManager.get(p).storage().clear();
		PocketManager.get(p).setRules(RuleList.EMPTY_WHITELIST);
		PocketManager.get(p).setAutoStore(true);
		return p;
	}

	private static long dirt(ServerPlayer p) {
		return PocketManager.get(p).storage().amount(ItemKey.of(new ItemStack(Items.DIRT)));
	}

	@GameTest
	public void pocketsForEveryPlayer(GameTestHelper helper) {
		ServerPlayer p = player(helper, "bp-cmd-player");
		CommandSourceStack source = p.createCommandSourceStack();
		PocketManager.get(p).storage().insert(ItemKey.of(new ItemStack(Items.DIRT)), 10);
		helper.assertValueEqual(run(helper, source, "pockets"), 1, "/pockets: one kind of item");
		run(helper, source, "pockets autostore off");
		check(helper, !PocketManager.get(p).autoStore(), "auto-store off");
		run(helper, source, "pockets mode blacklist");
		helper.assertValueEqual(PocketManager.get(p).rules().mode(), RuleMode.BLACKLIST, "rule mode");
		run(helper, source, "pockets rule add dirt");
		run(helper, source, "pockets rules");
		// the old admin subtree is gone, and players reach no admin command
		check(helper, fails(helper, source, "pockets admin " + p.getScoreboardName() + " list"), "/pockets admin removed");
		check(helper, fails(helper, source, "bottomlesspockets reload"), "reload needs OP");
		check(helper, fails(helper, source, "bottomlesspockets clear " + p.getScoreboardName()), "clear needs OP");
		// menu is for everybody; the mock player has no client mod, so it fails cleanly
		helper.assertValueEqual(run(helper, source, "bottomlesspockets menu"), 0, "menu without the client mod");
		helper.succeed();
	}

	@GameTest
	public void adminCommands(GameTestHelper helper) {
		ServerPlayer target = player(helper, "bp-cmd-target");
		ServerPlayer admin = player(helper, "bp-cmd-admin");
		CommandSourceStack op = helper.getLevel().getServer().createCommandSourceStack();
		String name = target.getScoreboardName();
		run(helper, op, "bottomlesspockets give " + name + " minecraft:dirt 5000000000");
		helper.assertValueEqual(dirt(target), 5_000_000_000L, "given");
		run(helper, op, "bottomlesspockets take " + name + " minecraft:dirt 64");
		helper.assertValueEqual(dirt(target), 5_000_000_000L - 64, "taken");
		helper.assertValueEqual(run(helper, op, "bottomlesspockets list " + name), 1, "list: one kind");
		run(helper, op.withEntity(admin), "bottomlesspockets inventory " + name);
		check(helper, admin.containerMenu instanceof ChestMenu, "inventory view opened");
		admin.closeContainer();
		run(helper, op, "bottomlesspockets clear " + name);
		helper.assertValueEqual(PocketManager.get(target).storage().total(), 0L, "cleared");
		helper.succeed();
	}

	@GameTest
	public void reloadReadsTheFile(GameTestHelper helper) {
		PocketsConfig before = ConfigManager.get();
		CommandSourceStack op = helper.getLevel().getServer().createCommandSourceStack();
		try {
			PocketsConfig onDisk = ConfigCodec.parse(Files.readString(ConfigManager.file(), StandardCharsets.UTF_8)).config();
			// a different config in memory only; reload puts back what the file says
			ConfigManager.set(new PocketsConfig(onDisk.limitPerItem(), onDisk.limitTotal(), onDisk.blacklist(),
					onDisk.storeEverythingWhenFull(), onDisk.sidebarEnabled(), onDisk.sidebarSide(),
					!onDisk.showNotices(), onDisk.storeModifier(), onDisk.excludedScreens()));
			run(helper, op, "bottomlesspockets reload");
			helper.assertValueEqual(ConfigManager.get(), onDisk, "config after reload");
		} catch (IOException e) {
			throw new AssertionError(e);
		} finally {
			ConfigManager.set(before);
		}
		helper.succeed();
	}
}
