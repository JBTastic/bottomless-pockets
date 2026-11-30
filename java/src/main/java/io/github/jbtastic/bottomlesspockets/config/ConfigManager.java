package io.github.jbtastic.bottomlesspockets.config;

import io.github.jbtastic.bottomlesspockets.BottomlessPockets;
import io.github.jbtastic.bottomlesspockets.core.ConfigCodec;
import io.github.jbtastic.bottomlesspockets.core.PocketsConfig;
import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;
import net.fabricmc.loader.api.FabricLoader;

/** Holds the current config and reads/writes {@code config/bottomless_pockets.json}. */
public final class ConfigManager {
	private static volatile PocketsConfig current = PocketsConfig.DEFAULT;

	private ConfigManager() {
	}

	public static Path file() {
		return FabricLoader.getInstance().getConfigDir().resolve("bottomless_pockets.json");
	}

	public static PocketsConfig get() {
		return current;
	}

	/** Replaces the config (tests, config screen) without touching the file. */
	public static void set(PocketsConfig config) {
		current = config;
	}

	public static List<String> load() {
		Path file = file();
		if (!Files.exists(file)) {
			current = PocketsConfig.DEFAULT;
			save(current);
			return List.of();
		}
		try {
			ConfigCodec.Result r = ConfigCodec.parse(Files.readString(file));
			current = r.config();
			r.warnings().forEach(w -> BottomlessPockets.LOGGER.warn("Config: {}", w));
			return r.warnings();
		} catch (IOException e) {
			BottomlessPockets.LOGGER.warn("Config not readable, using defaults", e);
			current = PocketsConfig.DEFAULT;
			return List.of("not readable: " + e.getMessage());
		}
	}

	public static boolean save(PocketsConfig config) {
		current = config;
		try {
			Files.createDirectories(file().getParent());
			Files.writeString(file(), ConfigCodec.write(config));
			return true;
		} catch (IOException e) {
			BottomlessPockets.LOGGER.warn("Config could not be saved", e);
			return false;
		}
	}
}
