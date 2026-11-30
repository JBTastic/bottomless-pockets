package io.github.jbtastic.bottomlesspockets.core;

import java.util.ArrayList;
import java.util.List;
import java.util.Objects;

/** Rules plus mode: an item is listed if a normal rule matches and no exception does. */
public record RuleList(RuleMode mode, List<Rule> rules) {
	public static final RuleList EMPTY_WHITELIST = new RuleList(RuleMode.WHITELIST, List.of());

	public RuleList {
		Objects.requireNonNull(mode, "mode");
		rules = List.copyOf(rules);
	}

	public static RuleList parse(RuleMode mode, List<String> texts) {
		List<Rule> rules = new ArrayList<>();
		for (String t : texts) {
			rules.add(Rule.parse(t));
		}
		return new RuleList(mode, rules);
	}

	public boolean isListed(ItemInfo item) {
		boolean listed = false;
		for (Rule r : rules) {
			if (r.matches(item)) {
				if (r.exception()) {
					return false;
				}
				listed = true;
			}
		}
		return listed;
	}

	public boolean shouldStore(ItemInfo item) {
		return mode == RuleMode.WHITELIST ? isListed(item) : !isListed(item);
	}

	public List<String> texts() {
		return rules.stream().map(Rule::text).toList();
	}

	public RuleList withRule(Rule rule) {
		if (texts().contains(rule.text())) {
			return this;
		}
		List<Rule> next = new ArrayList<>(rules);
		next.add(rule);
		return new RuleList(mode, next);
	}

	public RuleList withoutRule(String text) {
		return new RuleList(mode, rules.stream().filter(r -> !r.text().equals(text)).toList());
	}

	public RuleList withMode(RuleMode newMode) {
		return new RuleList(newMode, rules);
	}
}
