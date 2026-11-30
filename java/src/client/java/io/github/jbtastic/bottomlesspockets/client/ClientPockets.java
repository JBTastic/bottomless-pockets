package io.github.jbtastic.bottomlesspockets.client;

import io.github.jbtastic.bottomlesspockets.network.Payloads;

/** What the server last told this client about its infinite inventory. */
public final class ClientPockets {
	private static volatile Payloads.Sync last;

	private ClientPockets() {
	}

	public static Payloads.Sync last() {
		return last;
	}

	static void update(Payloads.Sync sync) {
		last = sync;
	}

	static void clear() {
		last = null;
	}
}
