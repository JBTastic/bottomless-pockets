package io.github.jbtastic.bottomlesspockets.core;

import static org.junit.jupiter.api.Assertions.assertEquals;

import com.google.gson.JsonElement;
import com.google.gson.JsonObject;
import java.util.ArrayList;
import java.util.List;
import java.util.stream.Stream;
import org.junit.jupiter.api.DynamicTest;
import org.junit.jupiter.api.TestFactory;

class FormatTest {
	private static final JsonObject SPEC = Spec.load("format.json");

	@TestFactory
	Stream<DynamicTest> cases() {
		List<DynamicTest> tests = new ArrayList<>();
		for (JsonElement el : SPEC.getAsJsonArray("cases")) {
			long n = el.getAsJsonArray().get(0).getAsLong();
			String want = el.getAsJsonArray().get(1).getAsString();
			tests.add(DynamicTest.dynamicTest(n + " -> " + want, () -> assertEquals(want, AmountFormat.compact(n))));
		}
		return tests.stream();
	}
}
