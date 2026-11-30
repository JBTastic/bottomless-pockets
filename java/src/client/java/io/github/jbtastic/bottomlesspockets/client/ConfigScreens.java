package io.github.jbtastic.bottomlesspockets.client;

import dev.isxander.yacl3.api.ConfigCategory;
import dev.isxander.yacl3.api.Option;
import dev.isxander.yacl3.api.OptionDescription;
import dev.isxander.yacl3.api.OptionGroup;
import dev.isxander.yacl3.api.YetAnotherConfigLib;
import dev.isxander.yacl3.api.controller.DoubleFieldControllerBuilder;
import dev.isxander.yacl3.api.controller.EnumControllerBuilder;
import dev.isxander.yacl3.api.controller.IntegerFieldControllerBuilder;
import dev.isxander.yacl3.api.controller.TickBoxControllerBuilder;
import dev.isxander.yacl3.api.controller.LongFieldControllerBuilder;
import dev.isxander.yacl3.api.controller.StringControllerBuilder;
import dev.isxander.yacl3.api.ListOption;
import io.github.jbtastic.bottomlesspockets.config.ConfigManager;
import io.github.jbtastic.bottomlesspockets.core.PocketsConfig;
import io.github.jbtastic.bottomlesspockets.core.Rule;
import io.github.jbtastic.bottomlesspockets.core.SidebarLayout;
import java.util.ArrayList;
import java.util.List;
import net.minecraft.client.gui.screens.Screen;
import net.minecraft.network.chat.Component;

/**
 * Config screen (YACL). The values are collected first and only applied when the whole config
 * is valid; invalid blacklist rules are dropped.
 */
public final class ConfigScreens {
	private static final String KEY = "config.bottomless_pockets.";

	private ConfigScreens() {
	}

	private static Component t(String key) {
		return Component.translatable(KEY + key);
	}

	private static OptionDescription d(String key) {
		return OptionDescription.of(Component.translatable(KEY + key + ".desc"));
	}

	/** Mutable copy of the config while the screen is open. */
	public static final class Draft {
		long limitPerItem;
		long limitTotal;
		List<String> blacklist;
		boolean storeEverythingWhenFull;
		boolean sidebarEnabled;
		SidebarLayout.Side sidebarSide;
		boolean showNotices;
		PocketsConfig.StoreModifier storeModifier;
		List<String> excludedScreens;

		static Draft of(PocketsConfig c) {
			Draft d = new Draft();
			d.limitPerItem = c.limitPerItem();
			d.limitTotal = c.limitTotal();
			d.blacklist = new ArrayList<>(c.blacklist());
			d.storeEverythingWhenFull = c.storeEverythingWhenFull();
			d.sidebarEnabled = c.sidebarEnabled();
			d.sidebarSide = c.sidebarSide();
			d.showNotices = c.showNotices();
			d.storeModifier = c.storeModifier();
			d.excludedScreens = new ArrayList<>(c.excludedScreens());
			return d;
		}

		PocketsConfig toConfig() {
			return new PocketsConfig(Math.max(0, limitPerItem), Math.max(0, limitTotal),
					blacklist.stream().map(String::trim).filter(Rule::isValid).toList(), storeEverythingWhenFull,
					sidebarEnabled, sidebarSide, showNotices, storeModifier,
					excludedScreens.stream().map(String::trim).filter(s -> !s.isEmpty()).toList());
		}
	}

	public static Screen create(Screen parent) {
		return build(Draft.of(ConfigManager.get())).generateScreen(parent);
	}

	private static Option<Boolean> toggle(String key, boolean def, java.util.function.Supplier<Boolean> get,
			java.util.function.Consumer<Boolean> set) {
		return Option.<Boolean>createBuilder().name(t(key)).description(d(key)).binding(def, get, set)
				.controller(TickBoxControllerBuilder::create).build();
	}

	public static YetAnotherConfigLib build(Draft draft) {
		PocketsConfig def = PocketsConfig.DEFAULT;
		return YetAnotherConfigLib.createBuilder()
				.title(Component.literal("Bottomless Pockets"))
				.category(ConfigCategory.createBuilder()
						.name(t("category.sidebar"))
						.option(toggle("sidebarEnabled", def.sidebarEnabled(), () -> draft.sidebarEnabled,
								v -> draft.sidebarEnabled = v))
						.option(Option.<SidebarLayout.Side>createBuilder().name(t("sidebarSide")).description(d("sidebarSide"))
								.binding(def.sidebarSide(), () -> draft.sidebarSide, v -> draft.sidebarSide = v)
								.controller(o -> EnumControllerBuilder.create(o).enumClass(SidebarLayout.Side.class)
										.formatValue(v -> t("side." + v.name().toLowerCase())))
								.build())
						.option(Option.<PocketsConfig.StoreModifier>createBuilder().name(t("storeModifier"))
								.description(d("storeModifier"))
								.binding(def.storeModifier(), () -> draft.storeModifier, v -> draft.storeModifier = v)
								.controller(o -> EnumControllerBuilder.create(o).enumClass(PocketsConfig.StoreModifier.class))
								.build())
						.option(toggle("showNotices", def.showNotices(), () -> draft.showNotices,
								v -> draft.showNotices = v))
						.option(ListOption.<String>createBuilder().name(t("excludedScreens")).description(d("excludedScreens"))
								.binding(def.excludedScreens(), () -> draft.excludedScreens,
										v -> draft.excludedScreens = new ArrayList<>(v))
								.controller(StringControllerBuilder::create).initial("").build())
						.build())
				.category(ConfigCategory.createBuilder()
						.name(t("category.server"))
						.tooltip(t("category.server.desc"))
						.option(Option.<Long>createBuilder().name(t("limitPerItem")).description(d("limitPerItem"))
								.binding(def.limitPerItem(), () -> draft.limitPerItem, v -> draft.limitPerItem = v)
								.controller(o -> LongFieldControllerBuilder.create(o).min(0L)).build())
						.option(Option.<Long>createBuilder().name(t("limitTotal")).description(d("limitTotal"))
								.binding(def.limitTotal(), () -> draft.limitTotal, v -> draft.limitTotal = v)
								.controller(o -> LongFieldControllerBuilder.create(o).min(0L)).build())
						.option(toggle("storeEverythingWhenFull", def.storeEverythingWhenFull(),
								() -> draft.storeEverythingWhenFull, v -> draft.storeEverythingWhenFull = v))
						.option(ListOption.<String>createBuilder().name(t("blacklist")).description(d("blacklist"))
								.binding(def.blacklist(), () -> draft.blacklist, v -> draft.blacklist = new ArrayList<>(v))
								.controller(StringControllerBuilder::create).initial("").build())
						.build())
				.save(() -> ConfigManager.save(draft.toConfig()))
				.build();
	}
}
