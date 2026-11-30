package io.github.jbtastic.bottomlesspockets.core;

import java.util.HashMap;
import java.util.LinkedHashMap;
import java.util.Map;
import java.util.Set;

/**
 * Infinite storage: key -&gt; amount (long), see spec/storage.json. Optional limits per item and
 * in total (0 = none); amounts never overflow. Every accepted change bumps a sequence counter
 * stored per key (for "recently changed" sorting) and marks the storage dirty.
 */
public final class Storage<K> {
	private final Map<K, Long> amounts = new LinkedHashMap<>();
	private final Map<K, Long> changed = new HashMap<>();
	private final long limitPerItem;
	private final long limitTotal;
	private long total;
	private long sequence;
	private boolean dirty;

	public Storage(long limitPerItem, long limitTotal) {
		if (limitPerItem < 0 || limitTotal < 0) {
			throw new IllegalArgumentException("limits must be >= 0");
		}
		this.limitPerItem = limitPerItem;
		this.limitTotal = limitTotal;
	}

	/** Adds up to {@code count}; returns how many were accepted. */
	public long insert(K key, long count) {
		if (count <= 0) {
			return 0;
		}
		long have = amount(key);
		long accept = Math.min(count, Long.MAX_VALUE - have);
		if (limitPerItem > 0) {
			accept = Math.min(accept, Math.max(0, limitPerItem - have));
		}
		if (limitTotal > 0) {
			accept = Math.min(accept, Math.max(0, limitTotal - total));
		}
		if (accept <= 0) {
			return 0;
		}
		amounts.put(key, have + accept);
		total = total > Long.MAX_VALUE - accept ? Long.MAX_VALUE : total + accept;
		touch(key);
		return accept;
	}

	/** Takes min(count, amount, maxStack); returns how many were taken. */
	public long extract(K key, long count, int maxStack) {
		long have = amount(key);
		long take = Math.min(Math.min(count, have), maxStack);
		if (take <= 0) {
			return 0;
		}
		if (have == take) {
			amounts.remove(key);
		} else {
			amounts.put(key, have - take);
		}
		total = Math.max(0, total - take);
		touch(key);
		return take;
	}

	private void touch(K key) {
		changed.put(key, ++sequence);
		dirty = true;
	}

	/** Loads an entry from disk without marking the storage dirty. */
	public void restore(K key, long amount, long changedAt) {
		if (amount <= 0) {
			return;
		}
		Long old = amounts.put(key, amount);
		changed.put(key, changedAt);
		if (old != null) {
			total = Math.max(0, total - old);
		}
		total = total > Long.MAX_VALUE - amount ? Long.MAX_VALUE : total + amount;
		sequence = Math.max(sequence, changedAt);
	}

	public long amount(K key) {
		return amounts.getOrDefault(key, 0L);
	}

	/** Last change counter of a key (0 = never). */
	public long changed(K key) {
		return amounts.containsKey(key) || changed.containsKey(key) ? changed.getOrDefault(key, 0L) : 0;
	}

	public Set<K> keys() {
		return amounts.keySet();
	}

	public Map<K, Long> snapshot() {
		return new HashMap<>(amounts);
	}

	public long total() {
		return total;
	}

	public boolean isEmpty() {
		return amounts.isEmpty();
	}

	public void clear() {
		if (!amounts.isEmpty()) {
			amounts.clear();
			changed.clear();
			total = 0;
			dirty = true;
		}
	}

	public boolean isDirty() {
		return dirty;
	}

	public void clearDirty() {
		dirty = false;
	}

	public void markDirty() {
		dirty = true;
	}
}
