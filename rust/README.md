# Bottomless Pockets for Horizon (Rust)

Status: **work in progress, not released yet.**

- `core/`: the game-independent logic, a 1:1 port of `java/core` (storage with limits and
  overflow capping, search and auto-store rules, sorting, tabs, sidebar layout, amount format,
  config file). `cargo test` runs it against the same `spec/*.json` test cases as the Java
  tests.
- The Horizon mod itself is not written yet. It needs Horizon's mod SDK, which is currently
  not downloadable: the official `horizon-rust/horizon` repository is offline.

```bash
cd rust
cargo test
```
