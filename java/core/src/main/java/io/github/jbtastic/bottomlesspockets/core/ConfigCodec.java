package io.github.jbtastic.bottomlesspockets.core;

import com.google.gson.GsonBuilder;
import com.google.gson.JsonArray;
import com.google.gson.JsonElement;
import com.google.gson.JsonObject;
import com.google.gson.JsonParser;
import com.google.gson.JsonPrimitive;
import java.util.ArrayList;
import java.util.List;
import java.util.Locale;
import java.util.function.Predicate;

/** Reads and writes {@link PocketsConfig} as JSON; never fails, falls back to defaults with warnings. */
public final class ConfigCodec {
	public record Result(PocketsConfig config, List<String> warnings) {
	}

	private ConfigCodec() {
	}

	public static Result parse(String json) {
		List<String> warnings = new ArrayList<>();
		JsonObject o;
		try {
			JsonElement root = JsonParser.parseString(json);
			if (!root.isJsonObject()) {
				throw new IllegalStateException("not an object");
			}
			o = root.getAsJsonObject();
		} catch (RuntimeException e) {
			warnings.add("config is not valid JSON, using defaults: " + e.getMessage());
			return new Result(PocketsConfig.DEFAULT, warnings);
		}
		PocketsConfig d = PocketsConfig.DEFAULT;
		long limitPerItem = longField(o, "limitPerItem", d.limitPerItem(), warnings);
		long limitTotal = longField(o, "limitTotal", d.limitTotal(), warnings);
		List<String> blacklist = stringList(o, "blacklist", d.blacklist(), Rule::isValid, warnings);
		boolean full = boolField(o, "storeEverythingWhenFull", d.storeEverythingWhenFull(), warnings);
		boolean sidebar = boolField(o, "sidebarEnabled", d.sidebarEnabled(), warnings);
		SidebarLayout.Side side = enumField(o, "sidebarSide", SidebarLayout.Side.class, d.sidebarSide(), warnings);
		boolean notices = boolField(o, "showNotices", d.showNotices(), warnings);
		PocketsConfig.StoreModifier modifier = enumField(o, "storeModifier", PocketsConfig.StoreModifier.class,
				d.storeModifier(), warnings);
		List<String> excluded = stringList(o, "excludedScreens", d.excludedScreens(), s -> !s.isBlank(), warnings);
		return new Result(new PocketsConfig(limitPerItem, limitTotal, blacklist, full, sidebar, side, notices, modifier,
				excluded), warnings);
	}

	public static String write(PocketsConfig c) {
		JsonObject o = new JsonObject();
		o.addProperty("limitPerItem", c.limitPerItem());
		o.addProperty("limitTotal", c.limitTotal());
		JsonArray bl = new JsonArray();
		c.blacklist().forEach(bl::add);
		o.add("blacklist", bl);
		o.addProperty("storeEverythingWhenFull", c.storeEverythingWhenFull());
		o.addProperty("sidebarEnabled", c.sidebarEnabled());
		o.addProperty("sidebarSide", c.sidebarSide().name());
		o.addProperty("showNotices", c.showNotices());
		o.addProperty("storeModifier", c.storeModifier().name());
		JsonArray ex = new JsonArray();
		c.excludedScreens().forEach(ex::add);
		o.add("excludedScreens", ex);
		return new GsonBuilder().setPrettyPrinting().create().toJson(o);
	}

	private static JsonPrimitive primitive(JsonObject o, String key) {
		JsonElement e = o.get(key);
		return e != null && e.isJsonPrimitive() ? e.getAsJsonPrimitive() : null;
	}

	private static long longField(JsonObject o, String key, long def, List<String> warnings) {
		if (!o.has(key)) {
			return def;
		}
		JsonPrimitive p = primitive(o, key);
		if (p != null && p.isNumber()) {
			double v = p.getAsDouble();
			if (v >= 0 && v == Math.rint(v) && v < 9.223372036854775807E18) { // below 2^63, so getAsLong cannot wrap
				return p.getAsLong();
			}
		}
		warnings.add(key + ": expected a whole number >= 0, using " + def);
		return def;
	}

	private static boolean boolField(JsonObject o, String key, boolean def, List<String> warnings) {
		if (!o.has(key)) {
			return def;
		}
		JsonPrimitive p = primitive(o, key);
		if (p != null && p.isBoolean()) {
			return p.getAsBoolean();
		}
		warnings.add(key + ": expected true or false, using " + def);
		return def;
	}

	private static <E extends Enum<E>> E enumField(JsonObject o, String key, Class<E> type, E def,
			List<String> warnings) {
		if (!o.has(key)) {
			return def;
		}
		JsonPrimitive p = primitive(o, key);
		if (p != null && p.isString()) {
			try {
				return Enum.valueOf(type, p.getAsString().toUpperCase(Locale.ROOT));
			} catch (IllegalArgumentException ignored) {
				// falls through to the warning
			}
		}
		warnings.add(key + ": unknown value, using " + def);
		return def;
	}

	private static List<String> stringList(JsonObject o, String key, List<String> def, Predicate<String> valid,
			List<String> warnings) {
		if (!o.has(key)) {
			return def;
		}
		JsonElement e = o.get(key);
		if (!e.isJsonArray()) {
			warnings.add(key + ": expected a list, using the default");
			return def;
		}
		List<String> out = new ArrayList<>();
		for (JsonElement x : e.getAsJsonArray()) {
			if (x.isJsonPrimitive() && x.getAsJsonPrimitive().isString() && valid.test(x.getAsString())) {
				out.add(x.getAsString());
			} else {
				warnings.add(key + ": skipped invalid entry " + x);
			}
		}
		return out;
	}
}
