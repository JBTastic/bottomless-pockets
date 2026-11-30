package io.github.jbtastic.bottomlesspockets.core;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import com.google.gson.JsonArray;
import com.google.gson.JsonElement;
import com.google.gson.JsonObject;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.stream.Stream;
import org.junit.jupiter.api.DynamicTest;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.TestFactory;

class StorageTest {
	private static final JsonObject SPEC = Spec.load("storage.json");

	private static void run(Storage<String> s, JsonArray steps) {
		int i = 0;
		for (JsonElement el : steps) {
			i++;
			JsonArray st = el.getAsJsonArray();
			switch (st.get(0).getAsString()) {
				case "insert" -> assertEquals(st.get(3).getAsLong(), s.insert(st.get(1).getAsString(), st.get(2).getAsLong()),
						"step " + i);
				case "extract" -> assertEquals(st.get(4).getAsLong(),
						s.extract(st.get(1).getAsString(), st.get(2).getAsLong(), st.get(3).getAsInt()), "step " + i);
				case "expect" -> {
					Map<String, Long> want = new HashMap<>();
					st.get(1).getAsJsonObject().entrySet().forEach(e -> want.put(e.getKey(), e.getValue().getAsLong()));
					assertEquals(want, s.snapshot(), "step " + i);
				}
				default -> throw new IllegalArgumentException(st.toString());
			}
		}
	}

	@TestFactory
	Stream<DynamicTest> cases() {
		List<DynamicTest> tests = new ArrayList<>();
		for (JsonElement el : SPEC.getAsJsonArray("cases")) {
			JsonObject c = el.getAsJsonObject();
			tests.add(DynamicTest.dynamicTest(c.get("name").getAsString(), () -> {
				long perItem = c.has("limitPerItem") ? c.get("limitPerItem").getAsLong() : 0;
				long total = c.has("limitTotal") ? c.get("limitTotal").getAsLong() : 0;
				run(new Storage<>(perItem, total), c.getAsJsonArray("steps"));
			}));
		}
		return tests.stream();
	}

	@Test
	void changeOrder() {
		JsonObject c = SPEC.getAsJsonObject("changeOrder");
		Storage<String> s = new Storage<>(0, 0);
		run(s, c.getAsJsonArray("steps"));
		c.getAsJsonObject("expect").entrySet()
				.forEach(e -> assertEquals(e.getValue().getAsLong(), s.changed(e.getKey()), e.getKey()));
	}

	@Test
	void dirtyFlag() {
		Storage<String> s = new Storage<>(0, 0);
		assertFalse(s.isDirty());
		s.insert("dirt", 0);
		assertFalse(s.isDirty(), "rejected change is not dirty");
		s.insert("dirt", 1);
		assertTrue(s.isDirty());
		s.clearDirty();
		s.extract("dirt", 1, 64);
		assertTrue(s.isDirty());
	}

	@Test
	void restoreKeepsCounters() {
		Storage<String> s = new Storage<>(0, 0);
		s.restore("dirt", 10, 7);
		assertFalse(s.isDirty());
		assertEquals(10, s.amount("dirt"));
		assertEquals(7, s.changed("dirt"));
		s.insert("stone", 8);
		s.clearDirty();
		assertEquals(8, s.changed("stone"), "counter continues after the highest restored value");
		assertFalse(s.isDirty(), "restoring is not a change");
		s.restore("dirt", 20, 7);
		assertEquals(28, s.total(), "restoring a key again replaces it (20 dirt + 8 stone)");
	}
}
