package io.github.jbtastic.bottomlesspockets.pocket;

import io.github.jbtastic.bottomlesspockets.BottomlessPockets;
import io.github.jbtastic.bottomlesspockets.config.ConfigManager;
import io.github.jbtastic.bottomlesspockets.core.PocketsConfig;
import io.github.jbtastic.bottomlesspockets.network.Payloads;
import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.HashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.UUID;
import net.fabricmc.fabric.api.event.lifecycle.v1.ServerLifecycleEvents;
import net.fabricmc.fabric.api.event.lifecycle.v1.ServerTickEvents;
import net.fabricmc.fabric.api.networking.v1.ServerPlayConnectionEvents;
import net.fabricmc.fabric.api.networking.v1.ServerPlayNetworking;
import net.minecraft.nbt.CompoundTag;
import net.minecraft.nbt.NbtAccounter;
import net.minecraft.nbt.NbtIo;
import net.minecraft.server.MinecraftServer;
import net.minecraft.server.level.ServerPlayer;
import net.minecraft.world.level.storage.LevelResource;

/**
 * Loads, caches, saves and syncs the infinite inventories: one file per player and world,
 * {@code <world>/data/bottomless_pockets/<uuid>.dat}. Works for offline players too (admin
 * commands load the file and save it again).
 */
public final class PocketManager {
	private static final int SAVE_INTERVAL_TICKS = 20 * 60;
	private static final Map<UUID, PocketData> CACHE = new HashMap<>();
	private static final Set<UUID> NEEDS_SYNC = new HashSet<>();

	private PocketManager() {
	}

	public static void register() {
		ServerPlayConnectionEvents.JOIN.register((handler, sender, server) -> markSync(handler.player));
		ServerPlayConnectionEvents.DISCONNECT.register((handler, server) -> {
			UUID id = handler.player.getUUID();
			save(server, id);
			CACHE.remove(id);
			NEEDS_SYNC.remove(id);
		});
		ServerTickEvents.END_SERVER_TICK.register(PocketManager::onTick);
		ServerLifecycleEvents.SERVER_STOPPING.register(server -> {
			saveAll(server);
			CACHE.clear();
			NEEDS_SYNC.clear();
		});
	}

	public static Path dir(MinecraftServer server) {
		return server.getWorldPath(LevelResource.DATA).resolve(BottomlessPockets.MOD_ID);
	}

	public static Path file(MinecraftServer server, UUID id) {
		return dir(server).resolve(id + ".dat");
	}

	public static PocketData get(ServerPlayer player) {
		return get(player.level().getServer(), player.getUUID());
	}

	public static PocketData get(MinecraftServer server, UUID id) {
		return CACHE.computeIfAbsent(id, i -> load(server, i));
	}

	private static PocketData load(MinecraftServer server, UUID id) {
		PocketsConfig c = ConfigManager.get();
		Path file = file(server, id);
		if (Files.exists(file)) {
			try {
				CompoundTag tag = NbtIo.readCompressed(file, NbtAccounter.unlimitedHeap());
				return PocketData.load(tag, server.registryAccess(), c.limitPerItem(), c.limitTotal());
			} catch (IOException e) {
				BottomlessPockets.LOGGER.error("Could not read {}, keeping a copy and starting empty", file, e);
				try {
					Files.copy(file, file.resolveSibling(id + ".broken-" + System.currentTimeMillis() + ".dat"));
				} catch (IOException ignored) {
					// best effort
				}
			}
		}
		return new PocketData(c.limitPerItem(), c.limitTotal());
	}

	public static void save(MinecraftServer server, UUID id) {
		PocketData data = CACHE.get(id);
		if (data == null || !data.isDirty()) {
			return;
		}
		Path file = file(server, id);
		try {
			Files.createDirectories(file.getParent());
			Path tmp = file.resolveSibling(id + ".dat.tmp");
			NbtIo.writeCompressed(data.save(server.registryAccess()), tmp);
			Files.move(tmp, file, java.nio.file.StandardCopyOption.REPLACE_EXISTING,
					java.nio.file.StandardCopyOption.ATOMIC_MOVE);
			data.clearDirty();
		} catch (IOException e) {
			BottomlessPockets.LOGGER.error("Could not save {}", file, e);
		}
	}

	public static void saveAll(MinecraftServer server) {
		for (UUID id : new ArrayList<>(CACHE.keySet())) {
			save(server, id);
		}
	}

	/** Drops the cached copy (tests: simulate a restart). Saves first. */
	public static void unload(MinecraftServer server, UUID id) {
		save(server, id);
		CACHE.remove(id);
	}

	public static void markSync(ServerPlayer player) {
		NEEDS_SYNC.add(player.getUUID());
	}

	private static void onTick(MinecraftServer server) {
		if (!NEEDS_SYNC.isEmpty()) {
			for (UUID id : new ArrayList<>(NEEDS_SYNC)) {
				ServerPlayer player = server.getPlayerList().getPlayer(id);
				if (player != null) {
					sync(player);
				}
			}
			NEEDS_SYNC.clear();
		}
		if (server.getTickCount() % SAVE_INTERVAL_TICKS == 0) {
			saveAll(server);
		}
	}

	public static Payloads.Sync syncPayload(PocketData data) {
		List<Payloads.Entry> entries = new ArrayList<>();
		for (ItemKey key : data.storage().keys()) {
			entries.add(new Payloads.Entry(key.toStack(1), data.storage().amount(key), data.storage().changed(key)));
		}
		return new Payloads.Sync(entries, data.rules().mode(), data.rules().texts(), data.autoStore(), data.sort(),
				data.reversed(), data.tab());
	}

	private static void sync(ServerPlayer player) {
		if (ServerPlayNetworking.canSend(player, Payloads.Sync.TYPE)) {
			ServerPlayNetworking.send(player, syncPayload(get(player)));
		}
	}
}
