package io.github.jbtastic.bottomlesspockets.core;

/** Compact amounts for the grid: 999, 1.2k, 34M, 9.2E (spec/format.json). */
public final class AmountFormat {
	private static final char[] UNITS = {'k', 'M', 'G', 'T', 'P', 'E'};

	private AmountFormat() {
	}

	public static String compact(long n) {
		if (n <= 0) {
			return "0";
		}
		if (n < 1000) {
			return Long.toString(n);
		}
		long base = 1000;
		int unit = 0;
		while (unit < UNITS.length - 1 && n / base >= 1000) {
			base *= 1000;
			unit++;
		}
		long whole = n / base;
		if (whole < 10) {
			long tenth = (n / (base / 10)) % 10;
			return tenth == 0 ? whole + "" + UNITS[unit] : whole + "." + tenth + UNITS[unit];
		}
		return whole + "" + UNITS[unit];
	}
}
