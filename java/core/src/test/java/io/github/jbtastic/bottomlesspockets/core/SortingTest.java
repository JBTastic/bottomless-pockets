package io.github.jbtastic.bottomlesspockets.core;

import static org.junit.jupiter.api.Assertions.assertEquals;

import com.google.gson.JsonElement;
import com.google.gson.JsonObject;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.stream.Stream;
import org.junit.jupiter.api.DynamicTest;
import org.junit.jupiter.api.TestFactory;

class SortingTest {
	private static final JsonObject SPEC = Spec.load("sorting.json");

	@TestFactory
	Stream<DynamicTest> cases() {
		List<SortEntry<String>> entries = new ArrayList<>();
		for (Map.Entry<String, JsonElement> e : SPEC.getAsJsonObject("entries").entrySet()) {
			JsonObject o = e.getValue().getAsJsonObject();
			entries.add(new SortEntry<>(e.getKey(), o.get("id").getAsString(), o.get("name").getAsString(),
					o.get("amount").getAsLong(), o.get("changed").getAsLong()));
		}
		List<DynamicTest> tests = new ArrayList<>();
		for (JsonElement el : SPEC.getAsJsonArray("cases")) {
			JsonObject c = el.getAsJsonObject();
			SortOrder order = SortOrder.valueOf(c.get("order").getAsString());
			boolean reversed = c.get("reversed").getAsBoolean();
			tests.add(DynamicTest.dynamicTest(order + (reversed ? " reversed" : ""), () -> {
				List<String> got = Sorting.sort(entries, order, reversed).stream().map(SortEntry::value).toList();
				assertEquals(SearchTest.strings(c, "expect"), got);
			}));
		}
		return tests.stream();
	}
}
