package io.github.jbtastic.bottomlesspockets.command;

import com.mojang.brigadier.CommandDispatcher;
import com.mojang.brigadier.arguments.LongArgumentType;
import com.mojang.brigadier.arguments.StringArgumentType;
import com.mojang.brigadier.context.CommandContext;
import com.mojang.brigadier.exceptions.CommandSyntaxException;
import com.mojang.brigadier.exceptions.DynamicCommandExceptionType;
import io.github.jbtastic.bottomlesspockets.core.AmountFormat;
import io.github.jbtastic.bottomlesspockets.core.Rule;
import io.github.jbtastic.bottomlesspockets.core.RuleMode;
import io.github.jbtastic.bottomlesspockets.core.SortEntry;
import io.github.jbtastic.bottomlesspockets.core.SortOrder;
import io.github.jbtastic.bottomlesspockets.core.Sorting;
import io.github.jbtastic.bottomlesspockets.pocket.ItemKey;
import io.github.jbtastic.bottomlesspockets.pocket.PocketActions;
import io.github.jbtastic.bottomlesspockets.pocket.PocketData;
import io.github.jbtastic.bottomlesspockets.pocket.PocketManager;
import java.util.ArrayList;
import java.util.List;
import net.fabricmc.fabric.api.command.v2.CommandRegistrationCallback;
import net.minecraft.commands.CommandBuildContext;
import net.minecraft.commands.CommandSourceStack;
import net.minecraft.commands.Commands;
import net.minecraft.commands.arguments.EntityArgument;
import net.minecraft.commands.arguments.item.ItemArgument;
import net.minecraft.network.chat.Component;
import net.minecraft.server.level.ServerPlayer;
import net.minecraft.world.SimpleMenuProvider;
import net.minecraft.world.inventory.ChestMenu;
import net.minecraft.world.item.ItemStack;

/**
 * {@code /pockets}: own infinite inventory (list, store held item, auto-store, rules).
 * {@code /pockets admin <player> ...}: OPs view and edit other players' inventories.
 */
public final class PocketCommands {
	private static final DynamicCommandExceptionType INVALID_RULE = new DynamicCommandExceptionType(
			r -> Component.translatableWithFallback("command.bottomless_pockets.invalid_rule", "Invalid rule: %s", r));

	private PocketCommands() {
	}

	public static void register() {
		CommandRegistrationCallback.EVENT.register((d, registry, env) -> register(d, registry));
	}

	private static void register(CommandDispatcher<CommandSourceStack> d, CommandBuildContext registry) {
		d.register(Commands.literal("pockets")
				.executes(ctx -> list(ctx, ctx.getSource().getPlayerOrException()))
				.then(Commands.literal("store").executes(PocketCommands::storeHand))
				.then(Commands.literal("autostore")
						.executes(ctx -> autoStore(ctx, null))
						.then(Commands.literal("on").executes(ctx -> autoStore(ctx, true)))
						.then(Commands.literal("off").executes(ctx -> autoStore(ctx, false))))
				.then(Commands.literal("rules").executes(PocketCommands::rules))
				.then(Commands.literal("rule")
						.then(Commands.literal("add").then(Commands.argument("rule", StringArgumentType.word())
								.executes(ctx -> rule(ctx, true))))
						.then(Commands.literal("remove").then(Commands.argument("rule", StringArgumentType.word())
								.executes(ctx -> rule(ctx, false)))))
				.then(Commands.literal("mode")
						.then(Commands.literal("whitelist").executes(ctx -> mode(ctx, RuleMode.WHITELIST)))
						.then(Commands.literal("blacklist").executes(ctx -> mode(ctx, RuleMode.BLACKLIST))))
				.then(Commands.literal("admin").requires(Commands.hasPermission(Commands.LEVEL_GAMEMASTERS))
						.then(Commands.argument("player", EntityArgument.player())
								.then(Commands.literal("list").executes(ctx -> list(ctx, target(ctx))))
								.then(Commands.literal("clear").executes(PocketCommands::clear))
								.then(Commands.literal("inventory").executes(PocketCommands::openInventory))
								.then(Commands.literal("give").then(Commands.argument("item", ItemArgument.item(registry))
										.then(Commands.argument("count", LongArgumentType.longArg(1))
												.executes(ctx -> give(ctx, true)))))
								.then(Commands.literal("take").then(Commands.argument("item", ItemArgument.item(registry))
										.then(Commands.argument("count", LongArgumentType.longArg(1))
												.executes(ctx -> give(ctx, false))))))));
	}

	private static ServerPlayer target(CommandContext<CommandSourceStack> ctx) throws CommandSyntaxException {
		return EntityArgument.getPlayer(ctx, "player");
	}

	private static void reply(CommandContext<CommandSourceStack> ctx, String key, String fallback, Object... args) {
		ctx.getSource().sendSuccess(() -> Component.translatableWithFallback(key, fallback, args), false);
	}

	private static int list(CommandContext<CommandSourceStack> ctx, ServerPlayer player) {
		PocketData data = PocketManager.get(player);
		List<SortEntry<ItemKey>> entries = new ArrayList<>();
		for (ItemKey key : data.storage().keys()) {
			ItemStack stack = key.toStack(1);
			entries.add(new SortEntry<>(key, key.id(), stack.getHoverName().getString(), data.storage().amount(key),
					data.storage().changed(key)));
		}
		reply(ctx, "command.bottomless_pockets.list", "%s: %s kinds of items, %s in total", player.getName(),
				entries.size(), AmountFormat.compact(data.storage().total()));
		for (SortEntry<ItemKey> e : Sorting.sort(entries, SortOrder.AMOUNT, false).stream().limit(20).toList()) {
			ctx.getSource().sendSuccess(() -> Component.literal("  " + e.amount() + " × ")
					.append(e.value().toStack(1).getHoverName()), false);
		}
		return entries.size();
	}

	private static int storeHand(CommandContext<CommandSourceStack> ctx) throws CommandSyntaxException {
		ServerPlayer player = ctx.getSource().getPlayerOrException();
		ItemStack hand = player.getMainHandItem();
		long n = PocketActions.store(player, hand);
		reply(ctx, "command.bottomless_pockets.stored", "Stored %s", n);
		return (int) Math.min(n, Integer.MAX_VALUE);
	}

	private static int autoStore(CommandContext<CommandSourceStack> ctx, Boolean value) throws CommandSyntaxException {
		ServerPlayer player = ctx.getSource().getPlayerOrException();
		PocketData data = PocketManager.get(player);
		if (value != null) {
			data.setAutoStore(value);
			PocketManager.markSync(player);
		}
		reply(ctx, "command.bottomless_pockets.autostore", "Auto-store: %s", data.autoStore() ? "on" : "off");
		return data.autoStore() ? 1 : 0;
	}

	private static int rules(CommandContext<CommandSourceStack> ctx) throws CommandSyntaxException {
		PocketData data = PocketManager.get(ctx.getSource().getPlayerOrException());
		reply(ctx, "command.bottomless_pockets.rules", "Mode %s, rules: %s", data.rules().mode(),
				String.join(", ", data.rules().texts()));
		return data.rules().rules().size();
	}

	private static int rule(CommandContext<CommandSourceStack> ctx, boolean add) throws CommandSyntaxException {
		ServerPlayer player = ctx.getSource().getPlayerOrException();
		String text = StringArgumentType.getString(ctx, "rule");
		PocketData data = PocketManager.get(player);
		if (add) {
			if (!Rule.isValid(text)) {
				throw INVALID_RULE.create(text);
			}
			data.addRule(text);
		} else {
			data.removeRule(text);
		}
		PocketManager.markSync(player);
		return rules(ctx);
	}

	private static int mode(CommandContext<CommandSourceStack> ctx, RuleMode mode) throws CommandSyntaxException {
		ServerPlayer player = ctx.getSource().getPlayerOrException();
		PocketManager.get(player).setMode(mode);
		PocketManager.markSync(player);
		return rules(ctx);
	}

	private static int clear(CommandContext<CommandSourceStack> ctx) throws CommandSyntaxException {
		ServerPlayer player = target(ctx);
		PocketManager.get(player).storage().clear();
		PocketManager.markSync(player);
		reply(ctx, "command.bottomless_pockets.cleared", "Cleared the infinite inventory of %s", player.getName());
		return 1;
	}

	private static int give(CommandContext<CommandSourceStack> ctx, boolean give) throws CommandSyntaxException {
		ServerPlayer player = target(ctx);
		ItemKey key = ItemKey.of(ItemArgument.getItem(ctx, "item").createItemStack(1));
		long count = LongArgumentType.getLong(ctx, "count");
		long n = give ? PocketManager.get(player).storage().insert(key, count)
				: PocketManager.get(player).storage().extract(key, count, Integer.MAX_VALUE);
		PocketManager.markSync(player);
		reply(ctx, give ? "command.bottomless_pockets.given" : "command.bottomless_pockets.taken",
				give ? "Added %s × %s for %s" : "Removed %s × %s from %s", n, key.toStack(1).getHoverName(),
				player.getName());
		return (int) Math.min(n, Integer.MAX_VALUE);
	}

	/** Opens the target's vanilla inventory (36 slots + armor/offhand) as a chest for the OP. */
	private static int openInventory(CommandContext<CommandSourceStack> ctx) throws CommandSyntaxException {
		ServerPlayer admin = ctx.getSource().getPlayerOrException();
		ServerPlayer player = target(ctx);
		admin.openMenu(new SimpleMenuProvider((id, inv, p) -> ChestMenu.sixRows(id, inv, new PlayerInventoryView(player)),
				Component.translatableWithFallback("container.bottomless_pockets.inventory_of", "Inventory of %s",
						player.getName())));
		return 1;
	}
}
