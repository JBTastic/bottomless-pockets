package io.github.jbtastic.bottomlesspockets.core;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertThrows;

import com.google.gson.JsonElement;
import com.google.gson.JsonObject;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.TreeSet;
import java.util.function.Predicate;
import java.util.stream.Stream;
import org.junit.jupiter.api.DynamicTest;
import org.junit.jupiter.api.TestFactory;

class SearchTest {
	private static final JsonObject SPEC = Spec.load("search.json");
	private static final Map<String, ItemInfo> ITEMS = new LinkedHashMap<>();

	static {
		for (Map.Entry<String, JsonElement> e : SPEC.getAsJsonObject("items").entrySet()) {
			JsonObject o = e.getValue().getAsJsonObject();
			ITEMS.put(e.getKey(), new ItemInfo(o.get("id").getAsString(), o.get("name").getAsString(),
					strings(o, "tags"), strings(o, "tooltip")));
		}
	}

	static List<String> strings(JsonObject o, String key) {
		List<String> out = new ArrayList<>();
		for (JsonElement e : o.getAsJsonArray(key)) {
			out.add(e.getAsString());
		}
		return out;
	}

	private static Set<String> matching(Predicate<ItemInfo> p) {
		Set<String> out = new TreeSet<>();
		ITEMS.forEach((k, v) -> {
			if (p.test(v)) {
				out.add(k);
			}
		});
		return out;
	}

	private static Set<String> expected(JsonObject c, String key) {
		return new TreeSet<>(strings(c, key));
	}

	@TestFactory
	Stream<DynamicTest> search() {
		List<DynamicTest> tests = new ArrayList<>();
		for (JsonElement el : SPEC.getAsJsonArray("search")) {
			JsonObject c = el.getAsJsonObject();
			String q = c.get("query").getAsString();
			tests.add(DynamicTest.dynamicTest("search '" + q + "'", () -> {
				SearchQuery query = SearchQuery.parse(q);
				assertEquals(expected(c, "expect"), matching(query::matches));
			}));
		}
		return tests.stream();
	}

	@TestFactory
	Stream<DynamicTest> rules() {
		List<DynamicTest> tests = new ArrayList<>();
		for (JsonElement el : SPEC.getAsJsonArray("rules")) {
			JsonObject c = el.getAsJsonObject();
			String r = c.get("rule").getAsString();
			tests.add(DynamicTest.dynamicTest("rule '" + r + "'", () -> {
				if (c.has("error") && c.get("error").getAsBoolean()) {
					assertThrows(Rule.InvalidRuleException.class, () -> Rule.parse(r));
					assertFalse(Rule.isValid(r));
					return;
				}
				Rule rule = Rule.parse(r);
				assertEquals(expected(c, "expect"), matching(rule::matches));
			}));
		}
		return tests.stream();
	}

	@TestFactory
	Stream<DynamicTest> rulesets() {
		List<DynamicTest> tests = new ArrayList<>();
		for (JsonElement el : SPEC.getAsJsonArray("rulesets")) {
			JsonObject c = el.getAsJsonObject();
			RuleMode mode = RuleMode.valueOf(c.get("mode").getAsString().toUpperCase(java.util.Locale.ROOT));
			List<String> rules = strings(c, "rules");
			tests.add(DynamicTest.dynamicTest(mode + " " + rules, () -> {
				RuleList list = RuleList.parse(mode, rules);
				assertEquals(expected(c, "store"), matching(list::shouldStore));
			}));
		}
		return tests.stream();
	}
}
