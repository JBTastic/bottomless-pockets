package io.github.jbtastic.bottomlesspockets.core;

import static org.junit.jupiter.api.Assertions.assertEquals;

import com.google.gson.JsonElement;
import com.google.gson.JsonObject;
import java.util.ArrayList;
import java.util.List;
import java.util.stream.Stream;
import org.junit.jupiter.api.DynamicTest;
import org.junit.jupiter.api.TestFactory;

class LayoutTest {
	private static final JsonObject SPEC = Spec.load("layout.json");

	@TestFactory
	Stream<DynamicTest> cases() {
		List<DynamicTest> tests = new ArrayList<>();
		for (JsonElement el : SPEC.getAsJsonArray("cases")) {
			JsonObject c = el.getAsJsonObject();
			SidebarLayout.Side side = SidebarLayout.Side.valueOf(c.get("side").getAsString());
			tests.add(DynamicTest.dynamicTest(c.toString(), () -> {
				SidebarLayout l = SidebarLayout.compute(c.get("screen").getAsInt(), c.get("left").getAsInt(),
						c.get("right").getAsInt(), side);
				assertEquals(c.get("columns").getAsInt(), l.columns(), "columns");
				assertEquals(c.get("x").getAsInt(), l.x(), "x");
				assertEquals(c.get("width").getAsInt(), l.width(), "width");
			}));
		}
		return tests.stream();
	}
}
