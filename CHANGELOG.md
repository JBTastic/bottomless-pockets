# Changelog

All notable changes. Versions follow [semantic versioning](https://semver.org); every
release says which Minecraft version it is for and, for the Horizon files, which Horizon build
they are made and tested for (newer builds usually work, older ones are not supported).

## [1.1.0] - 2026-11-30

Minecraft **26.3**: Fabric (Java edition) and Horizon.
Horizon build: nightly-2026-11-22 (`f1bb66f`).

- Drop key over the sidebar, as over a slot: **Q** (the drop key) on a stored item throws one
  of it from the player, **Ctrl+Q** a stack (or what is left). Typing in the search field is
  unaffected. On Horizon it is always Q: the mod API does not tell a mod the drop key's binding.
- Commands restructured like Borrowed Wings:
  - `/pockets` (everyone) shows the list as before plus a line with auto-store on/off and the
    rule mode; `store`, `autostore [on|off]`, `rules`, `rule add|remove`, `mode` are unchanged.
  - New `/bottomlesspockets menu` (everyone) opens the config screen; it needs the mod on the
    client. On Horizon, which has no config screen, it points to the commands and the config file.
  - New `/bottomlesspockets reload` (OP) reads `config/bottomless_pockets.json` again.
  - The admin commands moved from `/pockets admin <player> ...` to `/bottomlesspockets list|clear|
    inventory <player>` and `/bottomlesspockets give|take <player> <item> <count>` (OP).
- Horizon: item tags are now checked through `registry_entry_in_tag`. `host.tags()` faulted in
  the WebAssembly client hooks, which stopped the whole mod: the sidebar vanished as soon as items
  were stored and the commands were "unknown".
- Horizon: ghost items on the cursor. Horizon does not send `SetCursorItem` for a mod's write
  to the cursor (only slot writes are synced), so after storing from the cursor the client still
  showed the stack there, and after a take the cursor stayed empty until the next click made the
  item appear in a slot. The server still writes the cursor, as in the Java mod; right after the
  request the client now sends one click that changes nothing (a Shift-click on an empty slot,
  or with every slot full a double-click on a full inventory slot), and Horizon's answer to that
  click carries the server's cursor. No inventory slot is used on the way, so nothing ever shows
  in a slot. Also for a matching cursor stack on Ctrl+double-click.
- Horizon: after Ctrl+click, a Ctrl+double-click right away could leave the first slot showing
  its stack on the client although it was stored (Horizon took the slot as synced when a click
  arrived in the same tick); the mod's own clicks now wait for the server's answer.
- Horizon: Shift-take, Ctrl+click and Ctrl+double-click on inventory slots now work in
  workstations (crafting table, merchant, anvil, ...). Taking onto and storing from the cursor
  there still does nothing (the API gives the server no cursor in these menus), nor does
  Ctrl+click on the workstation's own slots.

## [1.0.0] - 2026-11-30

Minecraft **26.3**: Fabric (Java edition) and Horizon.
Horizon build: nightly-2026-11-22 (`f1bb66f`).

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
