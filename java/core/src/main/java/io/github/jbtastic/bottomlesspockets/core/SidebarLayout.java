package io.github.jbtastic.bottomlesspockets.core;

/** Where the sidebar goes and how many columns fit (spec/layout.json). */
public record SidebarLayout(int columns, int x, int width) {
	public enum Side {
		LEFT, RIGHT
	}

	public static final int MARGIN = 4;
	public static final int EDGE = 2;
	public static final int CELL = 18;
	public static final int FRAME = 7;
	public static final int SCROLLBAR = 8;
	public static final int MIN_COLUMNS = 2;
	public static final int MAX_COLUMNS = 9;
	public static final SidebarLayout HIDDEN = new SidebarLayout(0, 0, 0);

	public static int width(int columns) {
		return FRAME + CELL * columns + SCROLLBAR + FRAME;
	}

	public static SidebarLayout compute(int screenWidth, int containerLeft, int containerRight, Side side) {
		int free = side == Side.RIGHT ? screenWidth - containerRight - MARGIN - EDGE : containerLeft - MARGIN - EDGE;
		int columns = Math.min(MAX_COLUMNS, Math.floorDiv(free - width(0), CELL));
		if (columns < MIN_COLUMNS) {
			return HIDDEN;
		}
		int w = width(columns);
		int x = side == Side.RIGHT ? containerRight + MARGIN : containerLeft - MARGIN - w;
		return new SidebarLayout(columns, x, w);
	}

	public boolean hidden() {
		return columns == 0;
	}
}
