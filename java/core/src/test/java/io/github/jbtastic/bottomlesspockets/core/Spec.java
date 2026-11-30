package io.github.jbtastic.bottomlesspockets.core;

import com.google.gson.JsonElement;
import com.google.gson.JsonObject;
import com.google.gson.JsonParser;
import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;

/** Reads the shared test cases from spec/ (the path comes from Gradle). */
final class Spec {
	private Spec() {
	}

	static JsonObject load(String file) {
		String dir = System.getProperty("spec.dir");
		if (dir == null) {
			throw new IllegalStateException("System property spec.dir is missing");
		}
		try {
			return JsonParser.parseString(Files.readString(Path.of(dir, file))).getAsJsonObject();
		} catch (IOException e) {
			throw new IllegalStateException("Spec file not readable: " + file, e);
		}
	}

	/** Number that may also be given as a "NaN"/"Infinity" string. */
	static double num(JsonElement e) {
		if (e.getAsJsonPrimitive().isString()) {
			return Double.parseDouble(e.getAsString());
		}
		return e.getAsDouble();
	}
}
