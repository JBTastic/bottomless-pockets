package de.jbtastic.bottomlesspockets.client;

import de.jbtastic.bottomlesspockets.client.mixin.AbstractContainerScreenAccessor;
import de.jbtastic.bottomlesspockets.config.ConfigManager;
import de.jbtastic.bottomlesspockets.core.AmountFormat;
import de.jbtastic.bottomlesspockets.core.ItemInfo;
import de.jbtastic.bottomlesspockets.core.PocketsConfig;
import de.jbtastic.bottomlesspockets.core.RuleMode;
import de.jbtastic.bottomlesspockets.core.SearchQuery;
import de.jbtastic.bottomlesspockets.core.SidebarLayout;
import de.jbtastic.bottomlesspockets.core.SortEntry;
import de.jbtastic.bottomlesspockets.core.SortOrder;
import de.jbtastic.bottomlesspockets.core.Sorting;
import de.jbtastic.bottomlesspockets.core.Tab;
import de.jbtastic.bottomlesspockets.network.Payloads;
import de.jbtastic.bottomlesspockets.pocket.ItemInfos;
import java.util.ArrayList;
import java.util.List;
import net.fabricmc.fabric.api.client.networking.v1.ClientPlayNetworking;
import net.fabricmc.fabric.api.client.screen.v1.ScreenEvents;
import net.fabricmc.fabric.api.client.screen.v1.ScreenKeyboardEvents;
import net.fabricmc.fabric.api.client.screen.v1.ScreenMouseEvents;
import net.fabricmc.fabric.api.client.screen.v1.Screens;
import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.Font;
import net.minecraft.client.gui.GuiGraphicsExtractor;
import net.minecraft.client.gui.components.AbstractWidget;
import net.minecraft.client.gui.components.Button;
import net.minecraft.client.gui.components.EditBox;
import net.minecraft.client.gui.screens.inventory.AbstractContainerScreen;
import net.minecraft.client.gui.screens.inventory.CreativeModeInventoryScreen;
import net.minecraft.client.input.KeyEvent;
import net.minecraft.client.input.MouseButtonEvent;
import net.minecraft.network.chat.Component;
import net.minecraft.network.protocol.common.custom.CustomPacketPayload;
import net.minecraft.world.inventory.Slot;
import net.minecraft.world.item.Item;
import net.minecraft.world.item.ItemStack;
import net.minecraft.world.item.TooltipFlag;
import com.mojang.blaze3d.platform.InputConstants;

/**
 * The sidebar on a container screen: tab and sort buttons, search field, item grid with
 * scrolling (like an ME terminal), the auto-store rules in their own tab. Also handles
 * modifier+click and modifier+double-click on slots to store items.
 */
public final class Sidebar {
	private static final int FRAME = SidebarLayout.FRAME;
	private static final int CELL = SidebarLayout.CELL;
	private static final int HEADER = 44;
	private static final int RULE_ROW = 11;
	private static final int BG = 0xF0181818;
	private static final int BORDER = 0xFF5A5A5A;
	private static final int CELL_BG = 0xFF2C2C2C;
	private static final int CELL_EDGE = 0xFF111111;
	private static final int HOVER = 0x80FFFFFF;
	private static final long DOUBLE_CLICK_MS = 300;

	/** Kept while the game runs, so the sidebar looks the same on the next screen. */
	private static String query = "";
	private static boolean collapsed;
	private static long lastStoreClick;
	private static int lastStoreSlot = -1;
	private static ItemStack lastStoreStack = ItemStack.EMPTY;

	private final AbstractContainerScreen<?> screen;
	private final AbstractContainerScreenAccessor access;
	private final List<AbstractWidget> widgets = new ArrayList<>();
	private SidebarLayout layout = SidebarLayout.HIDDEN;
	private int top;
	private int height;
	private int scroll;
	private EditBox search;
	private Button tabButton;
	private Button sortButton;
	private Button addRuleButton;
	private Button modeButton;
	private Button collapseButton;
	private List<Payloads.Entry> visible = List.of();
	private Payloads.Sync lastSync;
	private String lastQuery;
	private Tab lastTab;

	private static volatile Sidebar current;

	/** Screen area the sidebar covers, so item-list mods (JEI) can move out of the way. */
	public static List<net.minecraft.client.renderer.Rect2i> exclusionAreas() {
		Sidebar s = current;
		if (s == null || !s.active() || Minecraft.getInstance().gui.screen() != s.screen) {
			return List.of();
		}
		return List.of(new net.minecraft.client.renderer.Rect2i(s.panelX(), s.top, s.panelWidth(),
				s.collapsed ? 24 : s.height));
	}

	private Sidebar(AbstractContainerScreen<?> screen) {
		this.screen = screen;
		this.access = (AbstractContainerScreenAccessor) screen;
	}

	public static void register() {
		ScreenEvents.AFTER_INIT.register((mc, screen, w, h) -> {
			if (screen instanceof AbstractContainerScreen<?> container && applies(container)) {
				new Sidebar(container).attach();
			}
		});
	}

	private static boolean applies(AbstractContainerScreen<?> screen) {
		PocketsConfig c = ConfigManager.get();
		return c.sidebarEnabled() && !(screen instanceof CreativeModeInventoryScreen)
				&& !c.excludedScreens().contains(screen.getClass().getName());
	}

	// ---- setup -------------------------------------------------------------------------------

	private void attach() {
		computeLayout();
		Font font = Minecraft.getInstance().font;
		search = new EditBox(font, 0, 0, 10, 12, Component.translatable("bottomless_pockets.search"));
		search.setMaxLength(100);
		search.setHint(Component.translatable("bottomless_pockets.search"));
		search.setValue(query);
		search.setResponder(text -> {
			search.setTextColor(0xFFE0E0E0);
			search.setTooltip(null);
			query = text;
			scroll = 0;
		});
		tabButton = Button.builder(Component.empty(), b -> cycleTab(hasShift() ? -1 : 1)).build();
		sortButton = Button.builder(Component.empty(), b -> cycleSort()).build();
		addRuleButton = Button.builder(Component.literal("+"), b -> addRuleFromSearch())
				.tooltip(net.minecraft.client.gui.components.Tooltip.create(
						Component.translatable("bottomless_pockets.add_rule")))
				.build();
		modeButton = Button.builder(Component.empty(), b -> toggleMode()).build();
		collapseButton = Button.builder(Component.empty(), b -> {
			collapsed = !collapsed;
			placeWidgets();
		}).build();
		widgets.addAll(List.of(search, tabButton, sortButton, addRuleButton, modeButton, collapseButton));
		Screens.getWidgets(screen).addAll(widgets);
		placeWidgets();

		current = this;
		ScreenEvents.remove(screen).register(s -> {
			if (current == this) {
				current = null;
			}
		});
		ScreenEvents.afterBackground(screen).register((s, g, mx, my, d) -> renderBackground(g));
		ScreenEvents.afterExtract(screen).register((s, g, mx, my, d) -> renderForeground(g, mx, my));
		ScreenEvents.afterTick(screen).register(s -> placeWidgets());
		ScreenMouseEvents.allowMouseClick(screen).register((s, e) -> onClick(e));
		// releasing the mouse over the sidebar with an item on the cursor must not throw it out
		ScreenMouseEvents.allowMouseRelease(screen).register((s, e) -> !inside(e.x(), e.y()) || isOverWidget(e.x(), e.y()));
		ScreenMouseEvents.allowMouseScroll(screen).register((s, x, y, h, v) -> onScroll(x, y, v));
		ScreenKeyboardEvents.allowKeyPress(screen).register((s, e) -> onKey(e));
	}

	private void computeLayout() {
		int left = access.bottomlessPockets$leftPos();
		int right = left + access.bottomlessPockets$imageWidth();
		layout = SidebarLayout.compute(screen.width, left, right, ConfigManager.get().sidebarSide());
		top = Math.max(2, access.bottomlessPockets$topPos());
		height = Math.min(screen.height - top - 2, Math.max(access.bottomlessPockets$imageHeight(), HEADER + 3 * CELL + FRAME));
	}

	private boolean active() {
		return !layout.hidden() && ClientPockets.last() != null;
	}

	private int panelX() {
		return collapsed && ConfigManager.get().sidebarSide() == SidebarLayout.Side.LEFT ? layout.x() + layout.width() - 16
				: layout.x();
	}

	private int panelWidth() {
		return collapsed ? 16 : layout.width();
	}

	private void placeWidgets() {
		computeLayout();
		boolean show = active();
		Payloads.Sync sync = ClientPockets.last();
		Tab tab = sync == null ? Tab.ALL : sync.tab();
		int x = layout.x() + FRAME;
		int inner = layout.width() - 2 * FRAME;
		boolean open = show && !collapsed;
		place(tabButton, open, x, top + 4, inner - 2 * 18, 16);
		place(sortButton, open && tab != Tab.AUTO_STORE, x + inner - 2 * 18 + 1, top + 4, 17, 16);
		place(modeButton, open && tab == Tab.AUTO_STORE, x + inner - 2 * 18 + 1, top + 4, 17, 16);
		place(collapseButton, show, collapsed ? panelX() + 1 : x + inner - 17, top + 4, collapsed ? 14 : 17, 16);
		boolean rules = tab == Tab.AUTO_STORE;
		place(search, open, x + 1, top + 25, inner - (rules ? 20 : 2), 12);
		place(addRuleButton, open && rules, x + inner - 17, top + 23, 17, 16);
		if (sync != null) {
			tabButton.setMessage(Component.translatable("bottomless_pockets.tab." + tab.name().toLowerCase()));
			sortButton.setMessage(Component.literal(sortLabel(sync.sort()) + (sync.reversed() ? "↑" : "↓")));
			sortButton.setTooltip(net.minecraft.client.gui.components.Tooltip.create(Component.translatable(
					"bottomless_pockets.sort." + sync.sort().name().toLowerCase())));
			modeButton.setMessage(Component.literal(sync.mode() == RuleMode.WHITELIST ? "W" : "B"));
			modeButton.setTooltip(net.minecraft.client.gui.components.Tooltip.create(Component.translatable(
					"bottomless_pockets.mode." + sync.mode().name().toLowerCase())));
		}
		collapseButton.setMessage(Component.literal(collapsed ? "+" : "–"));
	}

	private static void place(AbstractWidget w, boolean visible, int x, int y, int width, int height) {
		w.visible = visible;
		w.active = visible;
		w.setX(x);
		w.setY(y);
		w.setWidth(Math.max(1, width));
		w.setHeight(height);
	}

	private static String sortLabel(SortOrder order) {
		return switch (order) {
			case AMOUNT -> "#";
			case NAME -> "A";
			case RECENT -> "⌚";
			case MOD -> "@";
		};
	}

	// ---- contents ----------------------------------------------------------------------------

	private int gridTop() {
		return top + HEADER;
	}

	private int rows() {
		return Math.max(1, (top + height - FRAME - gridTop()) / CELL);
	}

	private List<Payloads.Entry> visibleEntries() {
		Payloads.Sync sync = ClientPockets.last();
		if (sync != lastSync || !query.equals(lastQuery) || sync.tab() != lastTab) {
			lastSync = sync;
			lastQuery = query;
			lastTab = sync.tab();
			visible = filter(sync);
		}
		return visible;
	}

	private List<Payloads.Entry> filter(Payloads.Sync sync) {
		if (sync.tab() == Tab.AUTO_STORE) {
			return List.of();
		}
		SearchQuery q = SearchQuery.parse(query);
		boolean tooltips = query.contains("$");
		Minecraft mc = Minecraft.getInstance();
		List<SortEntry<Payloads.Entry>> list = new ArrayList<>();
		for (Payloads.Entry e : sync.entries()) {
			if (!sync.tab().shows(ItemInfos.flags(e.stack()))) {
				continue;
			}
			List<String> tooltip = List.of();
			if (tooltips && mc.level != null) {
				tooltip = e.stack().getTooltipLines(Item.TooltipContext.of(mc.level), mc.player, TooltipFlag.NORMAL)
						.stream().map(Component::getString).toList();
			}
			ItemInfo info = ItemInfos.info(e.stack(), tooltip);
			if (q.matches(info)) {
				list.add(new SortEntry<>(e, info.id(), info.name(), e.amount(), e.changed()));
			}
		}
		return Sorting.sort(list, sync.sort(), sync.reversed()).stream().map(SortEntry::value).toList();
	}

	private int maxScroll() {
		int total = (visibleEntries().size() + layout.columns() - 1) / layout.columns();
		return Math.max(0, total - rows());
	}

	/** Entry index under the mouse, or -1. */
	private int entryAt(double mx, double my) {
		int gx = layout.x() + FRAME;
		int gy = gridTop();
		if (mx < gx || my < gy || mx >= gx + layout.columns() * CELL || my >= gy + rows() * CELL) {
			return -1;
		}
		int col = (int) ((mx - gx) / CELL);
		int row = (int) ((my - gy) / CELL);
		int index = (scroll + row) * layout.columns() + col;
		return index < visibleEntries().size() ? index : -1;
	}

	private boolean inside(double mx, double my) {
		return active() && mx >= panelX() && mx < panelX() + panelWidth() && my >= top && my < top + (collapsed ? 24 : height);
	}

	// ---- drawing -----------------------------------------------------------------------------

	private void renderBackground(GuiGraphicsExtractor g) {
		if (!active()) {
			return;
		}
		int x = panelX();
		int w = panelWidth();
		int h = collapsed ? 24 : height;
		g.fill(x, top, x + w, top + h, BG);
		g.outline(x, top, w, h, BORDER);
		if (collapsed) {
			return;
		}
		if (ClientPockets.last().tab() == Tab.AUTO_STORE) {
			return;
		}
		int gx = layout.x() + FRAME;
		for (int r = 0; r < rows(); r++) {
			for (int c = 0; c < layout.columns(); c++) {
				int cx = gx + c * CELL;
				int cy = gridTop() + r * CELL;
				g.fill(cx, cy, cx + CELL, cy + CELL, CELL_EDGE);
				g.fill(cx + 1, cy + 1, cx + CELL - 1, cy + CELL - 1, CELL_BG);
			}
		}
		// scrollbar
		int sx = gx + layout.columns() * CELL + 2;
		int trackH = rows() * CELL;
		g.fill(sx, gridTop(), sx + 4, gridTop() + trackH, CELL_EDGE);
		int max = maxScroll();
		int thumbH = max == 0 ? trackH : Math.max(8, trackH * rows() / (rows() + max));
		int thumbY = max == 0 ? gridTop() : gridTop() + (trackH - thumbH) * scroll / max;
		g.fill(sx, thumbY, sx + 4, thumbY + thumbH, 0xFF8B8B8B);
	}

	private void renderForeground(GuiGraphicsExtractor g, int mx, int my) {
		if (!active() || collapsed) {
			return;
		}
		Font font = Minecraft.getInstance().font;
		Payloads.Sync sync = ClientPockets.last();
		if (sync.tab() == Tab.AUTO_STORE) {
			renderRules(g, font, sync, mx, my);
			return;
		}
		scroll = Math.min(scroll, maxScroll());
		List<Payloads.Entry> entries = visibleEntries();
		int gx = layout.x() + FRAME;
		int start = scroll * layout.columns();
		for (int i = 0; i < rows() * layout.columns() && start + i < entries.size(); i++) {
			Payloads.Entry e = entries.get(start + i);
			int cx = gx + (i % layout.columns()) * CELL + 1;
			int cy = gridTop() + (i / layout.columns()) * CELL + 1;
			g.item(e.stack(), cx, cy);
			g.itemDecorations(font, e.stack(), cx, cy, "");
			drawAmount(g, font, AmountFormat.compact(e.amount()), cx, cy);
		}
		int hovered = entryAt(mx, my);
		if (hovered >= 0) {
			int rel = hovered - start;
			int cx = gx + (rel % layout.columns()) * CELL + 1;
			int cy = gridTop() + (rel / layout.columns()) * CELL + 1;
			g.fill(cx, cy, cx + 16, cy + 16, HOVER);
			Payloads.Entry e = entries.get(hovered);
			if (screen.getMenu().getCarried().isEmpty()) {
				List<Component> lines = new ArrayList<>(Screens.getMinecraft(screen).level == null ? List.of()
						: e.stack().getTooltipLines(Item.TooltipContext.of(Minecraft.getInstance().level),
								Minecraft.getInstance().player, TooltipFlag.NORMAL));
				lines.add(Component.translatable("bottomless_pockets.stored", String.format("%,d", e.amount()))
						.withStyle(net.minecraft.ChatFormatting.GRAY));
				g.setTooltipForNextFrame(font, lines, e.stack().getTooltipImage(), mx, my);
			}
		}
		if (entries.isEmpty()) {
			g.text(font, Component.translatable(sync.entries().isEmpty() ? "bottomless_pockets.empty"
					: "bottomless_pockets.no_match"), gx + 2, gridTop() + 5, 0xFF8B8B8B, false);
		}
	}

	/** Amount at 3/4 size in the bottom right corner of the cell, so 4 characters fit. */
	private static void drawAmount(GuiGraphicsExtractor g, Font font, String text, int x, int y) {
		g.pose().pushMatrix();
		g.pose().translate(x + 17, y + 17);
		g.pose().scale(0.75f, 0.75f);
		g.text(font, text, -font.width(text), -8, 0xFFFFFFFF, true);
		g.pose().popMatrix();
	}

	private void renderRules(GuiGraphicsExtractor g, Font font, Payloads.Sync sync, int mx, int my) {
		int x = layout.x() + FRAME;
		int y = gridTop();
		int maxW = layout.width() - 2 * FRAME;
		List<String> rules = sync.rules();
		if (rules.isEmpty()) {
			g.textWithWordWrap(font, Component.translatable("bottomless_pockets.rules_hint"), x, y + 2, maxW,
					0xFF8B8B8B, false);
		}
		int max = Math.max(1, (top + height - FRAME - y) / RULE_ROW);
		scroll = Math.min(scroll, Math.max(0, rules.size() - max));
		for (int i = 0; i < max && scroll + i < rules.size(); i++) {
			String rule = rules.get(scroll + i);
			int ry = y + i * RULE_ROW;
			boolean hover = mx >= x && mx < x + maxW && my >= ry && my < ry + RULE_ROW;
			int color = rule.startsWith("!") ? 0xFFFF7070 : 0xFFE0E0E0;
			g.text(font, font.plainSubstrByWidth(rule, maxW - 10), x, ry + 1, color, false);
			if (hover) {
				g.text(font, "✕", x + maxW - 7, ry + 1, 0xFFFF5555, false);
			}
		}
	}

	// ---- input -------------------------------------------------------------------------------

	private static boolean hasShift() {
		return Minecraft.getInstance().hasShiftDown();
	}

	private static void send(CustomPacketPayload payload) {
		if (ClientPlayNetworking.canSend(payload.type())) {
			ClientPlayNetworking.send(payload);
		}
	}

	private static boolean modifierDown(MouseButtonEvent e) {
		Minecraft mc = Minecraft.getInstance();
		return switch (ConfigManager.get().storeModifier()) {
			case CTRL -> e.hasControlDown() || mc.hasControlDown();
			case ALT -> e.hasAltDown() || mc.hasAltDown();
			case SHIFT -> e.hasShiftDown() || mc.hasShiftDown();
		};
	}

	private boolean onClick(MouseButtonEvent e) {
		double mx = e.x();
		double my = e.y();
		if (!active()) {
			return true;
		}
		if (search.visible && search.isMouseOver(mx, my)) {
			screen.setFocused(search);
			search.setFocused(true);
			return true;
		}
		if (search.isFocused()) {
			search.setFocused(false);
			if (screen.getFocused() == search) {
				screen.setFocused(null);
			}
		}
		if (isOverWidget(mx, my)) {
			return true; // the screen gives the click to the widget
		}
		if (inside(mx, my)) {
			if (!collapsed) {
				clickPanel(e);
			}
			return false;
		}
		Slot slot = access.bottomlessPockets$slotAt(mx, my);
		if (modifierDown(e) && e.button() == InputConstants.MOUSE_BUTTON_LEFT && slot != null) {
			long now = System.currentTimeMillis();
			if (slot.index == lastStoreSlot && now - lastStoreClick < DOUBLE_CLICK_MS) {
				send(new Payloads.ActionRequest(Payloads.Action.STORE_MATCHING, lastStoreStack, slot.index));
				lastStoreSlot = -1;
				return false;
			}
			if (slot.hasItem()) {
				lastStoreClick = now;
				lastStoreSlot = slot.index;
				lastStoreStack = slot.getItem().copyWithCount(1);
				send(new Payloads.ActionRequest(Payloads.Action.STORE_SLOT, ItemStack.EMPTY, slot.index));
				return false;
			}
		}
		return true;
	}

	private boolean isOverWidget(double mx, double my) {
		for (AbstractWidget w : widgets) {
			if (w.visible && w.isMouseOver(mx, my)) {
				return true;
			}
		}
		return false;
	}

	private void clickPanel(MouseButtonEvent e) {
		Payloads.Sync sync = ClientPockets.last();
		ItemStack carried = screen.getMenu().getCarried();
		if (sync.tab() == Tab.AUTO_STORE) {
			clickRules(e, sync, carried);
			return;
		}
		if (!carried.isEmpty() && e.y() >= gridTop()) {
			send(new Payloads.ActionRequest(Payloads.Action.STORE_CARRIED, ItemStack.EMPTY, -1));
			return;
		}
		int index = entryAt(e.x(), e.y());
		if (index < 0) {
			return;
		}
		ItemStack key = visibleEntries().get(index).stack();
		Payloads.Action action = e.hasShiftDown() ? Payloads.Action.TAKE_TO_INVENTORY
				: e.button() == InputConstants.MOUSE_BUTTON_RIGHT ? Payloads.Action.TAKE_HALF : Payloads.Action.TAKE_STACK;
		send(new Payloads.ActionRequest(action, key, -1));
	}

	/** Rules tab: an item put in becomes a rule (the player keeps it); a click on a rule removes it. */
	private void clickRules(MouseButtonEvent e, Payloads.Sync sync, ItemStack carried) {
		if (e.y() < gridTop()) {
			return;
		}
		if (!carried.isEmpty()) {
			send(new Payloads.RuleRequest(Payloads.RuleOp.ADD, carried.typeHolder().getRegisteredName()));
			return;
		}
		int row = (int) ((e.y() - gridTop()) / RULE_ROW) + scroll;
		if (row >= 0 && row < sync.rules().size()) {
			send(new Payloads.RuleRequest(Payloads.RuleOp.REMOVE, sync.rules().get(row)));
		}
	}

	private boolean onScroll(double mx, double my, double amount) {
		if (!inside(mx, my) || collapsed) {
			return true;
		}
		Payloads.Sync sync = ClientPockets.last();
		int max = sync.tab() == Tab.AUTO_STORE ? Math.max(0, sync.rules().size() - 1) : maxScroll();
		scroll = Math.max(0, Math.min(max, scroll - (int) Math.signum(amount)));
		return false;
	}

	private boolean onKey(KeyEvent e) {
		if (search == null) {
			return true;
		}
		if (!search.isFocused() || !search.visible) {
			// the drop key over an entry throws one, with Ctrl a stack (vanilla's over a slot)
			return !(Minecraft.getInstance().options.keyDrop.matches(e) && dropHovered(e.hasControlDown() || Minecraft.getInstance().hasControlDown()));
		}
		if (e.isEscape()) {
			search.setFocused(false);
			return false;
		}
		if (e.key() == InputConstants.KEY_RETURN && ClientPockets.last() != null
				&& ClientPockets.last().tab() == Tab.AUTO_STORE) {
			addRuleFromSearch();
			return false;
		}
		search.keyPressed(e);
		return false; // typing must not close the screen (E) or trigger hotbar keys
	}

	/** Throws one of the entry under the mouse, or a stack; false over no entry. */
	private boolean dropHovered(boolean stack) {
		Payloads.Sync sync = ClientPockets.last();
		if (!active() || collapsed || sync == null || sync.tab() == Tab.AUTO_STORE) {
			return false;
		}
		Minecraft mc = Minecraft.getInstance();
		int index = entryAt(mc.mouseHandler.getScaledXPos(mc.getWindow()), mc.mouseHandler.getScaledYPos(mc.getWindow()));
		if (index < 0) {
			return false;
		}
		ItemStack key = visibleEntries().get(index).stack();
		send(new Payloads.ActionRequest(Payloads.Action.DROP, key, stack ? key.getMaxStackSize() : 1));
		return true;
	}

	private void cycleTab(int direction) {
		Payloads.Sync s = ClientPockets.last();
		if (s == null) {
			return;
		}
		Tab[] tabs = Tab.values();
		Tab next = tabs[Math.floorMod(s.tab().ordinal() + direction, tabs.length)];
		scroll = 0;
		send(new Payloads.ViewRequest(s.sort(), s.reversed(), next));
	}

	private void cycleSort() {
		Payloads.Sync s = ClientPockets.last();
		if (s == null) {
			return;
		}
		if (hasShift()) {
			send(new Payloads.ViewRequest(s.sort(), !s.reversed(), s.tab()));
		} else {
			send(new Payloads.ViewRequest(s.sort().next(), s.reversed(), s.tab()));
		}
	}

	private void toggleMode() {
		Payloads.Sync s = ClientPockets.last();
		if (s != null) {
			send(new Payloads.RuleRequest(
					s.mode() == RuleMode.WHITELIST ? Payloads.RuleOp.BLACKLIST : Payloads.RuleOp.WHITELIST, ""));
		}
	}

	private void addRuleFromSearch() {
		String text = search.getValue().trim();
		if (de.jbtastic.bottomlesspockets.core.Rule.isValid(text)) {
			send(new Payloads.RuleRequest(Payloads.RuleOp.ADD, text));
			search.setValue("");
		} else if (!text.isEmpty()) {
			search.setTextColor(0xFFFF5555);
			search.setTooltip(net.minecraft.client.gui.components.Tooltip.create(
					Component.translatable("bottomless_pockets.invalid_rule", text)));
		}
	}

	/** For tests: GUI position of the centre of grid cell {@code index} (null if hidden), and of the search box. */
	public static int[] cellCenter(AbstractContainerScreen<?> screen, int index) {
		Sidebar s = new Sidebar(screen);
		s.computeLayout();
		if (s.layout.hidden()) {
			return null;
		}
		int col = index % s.layout.columns();
		int row = index / s.layout.columns();
		return new int[] {s.layout.x() + FRAME + col * CELL + 9, s.gridTop() + row * CELL + 9};
	}

	/** The search text, kept across screens (for tests). */
	public static String query() {
		return query;
	}

	public static int[] searchCenter(AbstractContainerScreen<?> screen) {
		Sidebar s = new Sidebar(screen);
		s.computeLayout();
		return new int[] {s.layout.x() + FRAME + 10, s.top + 31};
	}
}
