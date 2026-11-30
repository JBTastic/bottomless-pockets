package io.github.jbtastic.bottomlesspockets.core;

import static org.junit.jupiter.api.Assertions.assertEquals;

import com.google.gson.JsonElement;
import com.google.gson.JsonObject;
import java.util.ArrayList;
import java.util.EnumSet;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.Set;
import java.util.stream.Stream;
import org.junit.jupiter.api.DynamicTest;
import org.junit.jupiter.api.TestFactory;

class TabsTest {
	private static final JsonObject SPEC = Spec.load("tabs.json");

	@TestFactory
	Stream<DynamicTest> cases() {
		Map<String, Set<ItemFlag>> items = new LinkedHashMap<>();
		for (Map.Entry<String, JsonElement> e : SPEC.getAsJsonObject("items").entrySet()) {
			Set<ItemFlag> flags = EnumSet.noneOf(ItemFlag.class);
			e.getValue().getAsJsonArray().forEach(f -> flags.add(ItemFlag.valueOf(f.getAsString().toUpperCase(Locale.ROOT))));
			items.put(e.getKey(), flags);
		}
		List<DynamicTest> tests = new ArrayList<>();
		for (JsonElement el : SPEC.getAsJsonArray("cases")) {
			JsonObject c = el.getAsJsonObject();
			Tab tab = Tab.valueOf(c.get("tab").getAsString());
			tests.add(DynamicTest.dynamicTest(tab.name(), () -> {
				List<String> got = new ArrayList<>();
				items.forEach((k, f) -> {
					if (tab.shows(f)) {
						got.add(k);
					}
				});
				assertEquals(SearchTest.strings(c, "expect"), got);
			}));
		}
		return tests.stream();
	}
}
