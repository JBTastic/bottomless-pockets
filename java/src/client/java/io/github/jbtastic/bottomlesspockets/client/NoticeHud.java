package io.github.jbtastic.bottomlesspockets.client;

import io.github.jbtastic.bottomlesspockets.config.ConfigManager;
import io.github.jbtastic.bottomlesspockets.core.AmountFormat;
import io.github.jbtastic.bottomlesspockets.network.Payloads;
import java.util.ArrayDeque;
import java.util.Deque;
import java.util.Iterator;
import net.minecraft.client.DeltaTracker;
import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.Font;
import net.minecraft.client.gui.GuiGraphicsExtractor;
import net.minecraft.world.item.ItemStack;

/** Small list at the bottom right: what auto-store just put away. Same items are merged. */
final class NoticeHud {
	private static final long SHOW_MS = 4000;
	private static final int MAX = 6;
	private static final Deque<Notice> NOTICES = new ArrayDeque<>();

	private static final class Notice {
		final ItemStack stack;
		long count;
		long until;

		Notice(ItemStack stack, long count) {
			this.stack = stack;
			this.count = count;
		}
	}

	private NoticeHud() {
	}

	static void add(Payloads.Notice n) {
		long until = System.currentTimeMillis() + SHOW_MS;
		for (Notice x : NOTICES) {
			if (ItemStack.isSameItemSameComponents(x.stack, n.stack())) {
				x.count += n.count();
				x.until = until;
				return;
			}
		}
		Notice x = new Notice(n.stack(), n.count());
		x.until = until;
		NOTICES.addFirst(x);
		while (NOTICES.size() > MAX) {
			NOTICES.removeLast();
		}
	}

	static int size() {
		return NOTICES.size();
	}

	static void render(GuiGraphicsExtractor g, DeltaTracker delta) {
		long now = System.currentTimeMillis();
		NOTICES.removeIf(n -> n.until < now);
		if (NOTICES.isEmpty() || !ConfigManager.get().showNotices()) {
			return;
		}
		Font font = Minecraft.getInstance().font;
		int y = g.guiHeight() - 20;
		Iterator<Notice> it = NOTICES.iterator();
		while (it.hasNext()) {
			Notice n = it.next();
			String text = "+" + AmountFormat.compact(n.count);
			int w = 18 + font.width(text);
			int x = g.guiWidth() - w - 4;
			g.fill(x - 2, y - 1, x + w + 2, y + 17, 0x90000000);
			g.item(n.stack, x, y);
			g.text(font, text, x + 18, y + 4, 0xFFFFFFFF, true);
			y -= 19;
		}
	}
}
