package io.github.jbtastic.bottomlesspockets.core;

import static org.junit.jupiter.api.Assertions.assertEquals;

import com.google.gson.JsonElement;
import com.google.gson.JsonObject;
import com.google.gson.JsonParser;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.stream.Stream;
import org.junit.jupiter.api.DynamicTest;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.TestFactory;

class ConfigTest {
	private static final JsonObject SPEC = Spec.load("config.json");

	private static JsonObject asJson(PocketsConfig c) {
		return JsonParser.parseString(ConfigCodec.write(c)).getAsJsonObject();
	}

	@Test
	void defaultsMatchSpec() {
		assertEquals(SPEC.getAsJsonObject("defaults"), asJson(PocketsConfig.DEFAULT));
	}

	@TestFactory
	Stream<DynamicTest> cases() {
		List<DynamicTest> tests = new ArrayList<>();
		for (JsonElement el : SPEC.getAsJsonArray("cases")) {
			JsonObject c = el.getAsJsonObject();
			tests.add(DynamicTest.dynamicTest(c.get("name").getAsString(), () -> {
				ConfigCodec.Result r = ConfigCodec.parse(c.get("json").getAsString());
				JsonObject want = SPEC.getAsJsonObject("defaults").deepCopy();
				for (Map.Entry<String, JsonElement> e : c.getAsJsonObject("expect").entrySet()) {
					want.add(e.getKey(), e.getValue());
				}
				assertEquals(want, asJson(r.config()));
				assertEquals(c.get("warnings").getAsInt(), r.warnings().size(), r.warnings().toString());
				assertEquals(r.config(), ConfigCodec.parse(ConfigCodec.write(r.config())).config(), "round trip");
			}));
		}
		return tests.stream();
	}
}
