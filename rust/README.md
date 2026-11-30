# Bottomless Pockets for Horizon (Rust)

Status: **work in progress, not released yet.**

- `core/`: the game-independent logic, a 1:1 port of `java/core` (storage with limits and
  overflow capping, search and auto-store rules, sorting, tabs, sidebar layout, amount format,
  config file). `cargo test` runs it against the same `spec/*.json` test cases as the Java
  tests.
- The Horizon mod is in [`../horizon`](../horizon). A Horizon package has to build from its own
  folder, so it carries a verbatim copy of `core/src` (its test `core_sync` checks that the copy
  matches this crate).

```bash
cd rust
cargo test
```
