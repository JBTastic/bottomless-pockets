# Changelog

All notable changes. Versions follow [semantic versioning](https://semver.org); every
release says which Minecraft version it is for.

## [1.0.0] - 2026-11-30

Minecraft **26.3**: Fabric (Java edition) and Horizon.

- Infinite extra inventory per player and world, shown as a sidebar next to every container
  screen (left or right), with scrolling, compact amounts and tooltips.
- Take out (left: stack, right: half, Shift: into the inventory), store (click with an item,
  Ctrl+click on a slot, Ctrl+double-click for all matching stacks).
- Search (`text`, `@mod`, `#tag`, `*wildcards*`, `$tooltip`, `-exclusion`), sorting (amount,
  name, recently added, mod), tabs (blocks, tools, weapons, armor, food, books).
- Auto-store on pickup with rules (ghost items or typed: `dirt`, `#planks`, `*_log`, `@create`,
  `!exceptions`), whitelist/blacklist, everything when the inventory is full; key to toggle,
  notices at the bottom right.
- Never stores from result slots (crafting, furnace, trading...). Amounts up to 9.2 quintillion.
- Config screen (YACL, Mod Menu), limits and a never-store list for servers, admin commands.
- JEI moves its item list out of the sidebar's way.
- Also for **Horizon** (Minecraft 26.3): a WebAssembly and a native package with the same
  features; differences in [horizon/README.md](horizon/README.md#differences-from-the-fabric-mod).
