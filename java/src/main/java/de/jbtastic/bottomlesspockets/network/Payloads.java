package de.jbtastic.bottomlesspockets.network;

import de.jbtastic.bottomlesspockets.BottomlessPockets;
import de.jbtastic.bottomlesspockets.core.RuleMode;
import de.jbtastic.bottomlesspockets.core.SortOrder;
import de.jbtastic.bottomlesspockets.core.Tab;
import java.util.ArrayList;
import java.util.List;
import net.fabricmc.fabric.api.networking.v1.PayloadTypeRegistry;
import net.minecraft.network.RegistryFriendlyByteBuf;
import net.minecraft.network.codec.StreamCodec;
import net.minecraft.network.protocol.common.custom.CustomPacketPayload;
import net.minecraft.resources.Identifier;
import net.minecraft.world.item.ItemStack;

/**
 * All packets. The server is authoritative: the client only sends intents, the server checks
 * them and answers with the new contents.
 */
public final class Payloads {
	private Payloads() {
	}

	private static <T extends CustomPacketPayload> CustomPacketPayload.Type<T> id(String path) {
		return new CustomPacketPayload.Type<>(Identifier.fromNamespaceAndPath(BottomlessPockets.MOD_ID, path));
	}

	/** One stored item kind: the item with count 1, the amount and its last-change counter. */
	public record Entry(ItemStack stack, long amount, long changed) {
	}

	/** Server → client: full contents and settings. */
	public record Sync(List<Entry> entries, RuleMode mode, List<String> rules, boolean autoStore, SortOrder sort,
			boolean reversed, Tab tab) implements CustomPacketPayload {
		public static final Type<Sync> TYPE = id("sync");
		public static final StreamCodec<RegistryFriendlyByteBuf, Sync> CODEC = StreamCodec.of((buf, p) -> {
			buf.writeVarInt(p.entries.size());
			for (Entry e : p.entries) {
				ItemStack.STREAM_CODEC.encode(buf, e.stack);
				buf.writeVarLong(e.amount);
				buf.writeVarLong(e.changed);
			}
			buf.writeEnum(p.mode);
			buf.writeVarInt(p.rules.size());
			p.rules.forEach(buf::writeUtf);
			buf.writeBoolean(p.autoStore);
			buf.writeEnum(p.sort);
			buf.writeBoolean(p.reversed);
			buf.writeEnum(p.tab);
		}, buf -> {
			int n = buf.readVarInt();
			List<Entry> entries = new ArrayList<>(n);
			for (int i = 0; i < n; i++) {
				entries.add(new Entry(ItemStack.STREAM_CODEC.decode(buf), buf.readVarLong(), buf.readVarLong()));
			}
			RuleMode mode = buf.readEnum(RuleMode.class);
			int r = buf.readVarInt();
			List<String> rules = new ArrayList<>(r);
			for (int i = 0; i < r; i++) {
				rules.add(buf.readUtf());
			}
			return new Sync(entries, mode, rules, buf.readBoolean(), buf.readEnum(SortOrder.class), buf.readBoolean(),
					buf.readEnum(Tab.class));
		});

		@Override
		public Type<? extends CustomPacketPayload> type() {
			return TYPE;
		}
	}

	/** What a click on the sidebar or a slot asks for. */
	public enum Action {
		TAKE_STACK, TAKE_HALF, TAKE_TO_INVENTORY, STORE_CARRIED, STORE_SLOT, STORE_MATCHING, TOGGLE_AUTO_STORE,
		/** The drop key over a sidebar entry: throw {@code slot} of {@code key} (1, or a stack with Ctrl). */
		DROP
	}

	/**
	 * Client → server: an action; {@code key} for TAKE_* and DROP, {@code slot} for
	 * STORE_SLOT/STORE_MATCHING (a menu slot) and the amount for DROP.
	 */
	public record ActionRequest(Action action, ItemStack key, int slot) implements CustomPacketPayload {
		public static final Type<ActionRequest> TYPE = id("action");
		public static final StreamCodec<RegistryFriendlyByteBuf, ActionRequest> CODEC = StreamCodec.of((buf, p) -> {
			buf.writeEnum(p.action);
			ItemStack.OPTIONAL_STREAM_CODEC.encode(buf, p.key);
			buf.writeVarInt(p.slot);
		}, buf -> new ActionRequest(buf.readEnum(Action.class), ItemStack.OPTIONAL_STREAM_CODEC.decode(buf),
				buf.readVarInt()));

		@Override
		public Type<? extends CustomPacketPayload> type() {
			return TYPE;
		}
	}

	/** Client → server: sorting and tab (remembered per player). */
	public record ViewRequest(SortOrder sort, boolean reversed, Tab tab) implements CustomPacketPayload {
		public static final Type<ViewRequest> TYPE = id("view");
		public static final StreamCodec<RegistryFriendlyByteBuf, ViewRequest> CODEC = StreamCodec.of((buf, p) -> {
			buf.writeEnum(p.sort);
			buf.writeBoolean(p.reversed);
			buf.writeEnum(p.tab);
		}, buf -> new ViewRequest(buf.readEnum(SortOrder.class), buf.readBoolean(), buf.readEnum(Tab.class)));

		@Override
		public Type<? extends CustomPacketPayload> type() {
			return TYPE;
		}
	}

	public enum RuleOp {
		ADD, REMOVE, WHITELIST, BLACKLIST
	}

	/** Client → server: change the auto-store rules ({@code text} for ADD/REMOVE). */
	public record RuleRequest(RuleOp op, String text) implements CustomPacketPayload {
		public static final Type<RuleRequest> TYPE = id("rule");
		public static final StreamCodec<RegistryFriendlyByteBuf, RuleRequest> CODEC = StreamCodec.of((buf, p) -> {
			buf.writeEnum(p.op);
			buf.writeUtf(p.text, 256);
		}, buf -> new RuleRequest(buf.readEnum(RuleOp.class), buf.readUtf(256)));

		@Override
		public Type<? extends CustomPacketPayload> type() {
			return TYPE;
		}
	}

	/** Server → client: something was stored automatically (for the list at the bottom right). */
	public record Notice(ItemStack stack, long count) implements CustomPacketPayload {
		public static final Type<Notice> TYPE = id("notice");
		public static final StreamCodec<RegistryFriendlyByteBuf, Notice> CODEC = StreamCodec.of((buf, p) -> {
			ItemStack.STREAM_CODEC.encode(buf, p.stack);
			buf.writeVarLong(p.count);
		}, buf -> new Notice(ItemStack.STREAM_CODEC.decode(buf), buf.readVarLong()));

		@Override
		public Type<? extends CustomPacketPayload> type() {
			return TYPE;
		}
	}

	public static void register() {
		PayloadTypeRegistry.clientboundPlay().register(Sync.TYPE, Sync.CODEC);
		PayloadTypeRegistry.clientboundPlay().register(Notice.TYPE, Notice.CODEC);
		PayloadTypeRegistry.clientboundPlay().register(OpenConfigPayload.TYPE, OpenConfigPayload.CODEC);
		PayloadTypeRegistry.serverboundPlay().register(ActionRequest.TYPE, ActionRequest.CODEC);
		PayloadTypeRegistry.serverboundPlay().register(ViewRequest.TYPE, ViewRequest.CODEC);
		PayloadTypeRegistry.serverboundPlay().register(RuleRequest.TYPE, RuleRequest.CODEC);
	}
}
