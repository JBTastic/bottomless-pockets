# Bottomless Pockets for Horizon

A port of the Fabric mod in [`../java`](../java) to [Horizon](https://github.com/rdbtCVS/horizon),
the Rust reimplementation of Minecraft, for **Minecraft 26.3**, made for Horizon build
**nightly-2026-11-22** (`f1bb66f`, see [Horizon version](#horizon-version)). One source, two
packages:

| Package | Folder | What's inside | Installed into |
|---|---|---|---|
| **WebAssembly** (recommended for players) | `wasm/` | `mod.wasm`, built here, plus its sources; runs sandboxed, nothing to compile | `horizon-mods/`, then enabled in `horizon-mods.txt` |
| **Native** | `native/` | Rust sources; the launcher compiles them against the game | `horizon-native-mods/`, built by the launcher |

Both have the same mod id (`bottomless_pockets`); install one of them, not both. A package
carries native code or WebAssembly, never both, hence two packages. They behave the same except
where the save files go (see the list of differences below).

## Horizon version

Horizon has no stable mod ABI: a package is made for one Horizon build, its **pin**. Both
packages pin **nightly-2026-11-22** (commit `f1bb66f353cf67f2aa4665293fc75c8d91186fc7`):

| File | Key | Read by |
|---|---|---|
| `native/horizon-mod.toml` | `[native] horizon` | the launcher, which compiles the native package for this build |
| `wasm/Cargo.toml` | `sdk` under `[package.metadata.horizon]` | `cargo horizon-mod build --wasm`, which builds `mod.wasm` against this build's SDK |

The workflows read the pin from `native/horizon-mod.toml` and fail when a `Cargo.toml` pins
another build. The release notes name the build the way Horizon does, `nightly-<date> (<short
sha>)`, or the short sha when no Nightly shipped it; the CHANGELOG names it for every release.

**Compatibility rule:** the Horizon files of a release are made and tested for the Horizon build
that release names. Newer builds usually work too (`cargo horizon-mod fits <file.hmod> --build
<build>` checks a package against another build). Older builds are not supported: a mod version
may use API calls or rely on fixes that an older build does not have.

Moving the pin to a newer build (`<build>` is `nightly-YYYY-MM-DD`, `nightly` or a commit sha):

```bash
(cd horizon/native && cargo horizon-mod update --horizon <build>)   # prints what the move breaks
(cd horizon/wasm && cargo horizon-mod update --horizon <build>)
```

Then install `cargo-horizon-mod` of the new commit (`cargo install ... --rev <sha>`,
and the same sha in the build commands here and in the main README), run the tests, check the
mod in the game, and name the new build in the CHANGELOG entry of the next release. CI builds its
`cargo-horizon-mod` from the pin by itself.

### The cursor workaround

Horizon nightly-2026-11-22 does not send a mod's server-side writes to the cursor to the client
(only slot writes are synced, no `SetCursorItem`), which left ghost stacks on the client's cursor.
The mod works around it: after taking onto or storing from the cursor, the client sends one click
that changes nothing, and Horizon's answer to that click carries the server's cursor (details in
the [differences](#differences-from-the-fabric-mod) below). The bug has been reported to the
Horizon developers.

Once a Horizon build fixes it, the next mod version removes the workaround and moves the pin to
that build. That version needs the fixed build or a newer one: on older builds the cursor would
show ghost stacks again. Its release notes, its CHANGELOG entry and the main README will say so.

## Layout

```
native/                the native package (a Horizon mod project) and the only copy of the code
  horizon-mod.toml     id bottomless_pockets, [native] pins
  Cargo.toml, .lock    depends on horizon-mod-api only (the pinned SDK in .horizon/sdk/)
  src/core/            the game-independent core: a verbatim copy of ../rust/core/src
                       (config_codec.rs excepted, see below); a test keeps them identical
  src/*.rs             the mod: server, actions, commands, payloads, save files, client
  assets/              language files (the Java mod's)
wasm/                  manifests of the wasm package; build.sh copies native/src and assets in
build.sh               packs both into dist/
```

Why a copy of the core and not a dependency: a native package must build from its own folder.
The launcher refuses paths leaving the mod, linked paths, git dependencies and `[patch]`, and the
packer refuses any `.rs` or `.toml` outside `src/` (so no second crate inside the package either).
A crates.io dependency would need a launcher lock (`horizon-launcher native-lock`), and `rust/core`
needs `serde`'s derive, while the SDK's own `serde_json` cannot be mixed with a mod-built one. So
`src/core/` is a copy; only `config_codec.rs` differs (it writes the JSON by hand with the SDK's
re-exported `serde_json`). The test `tests::core_sync` fails as soon as the copy and `rust/core`
drift apart, and `tests::config_spec` runs `spec/config.json` against the changed file.

## Building and testing

```bash
export HORIZON_SDK_BASE=https://horizon-mirror.nikitagrimm.de
# cargo-horizon-mod of the pinned build, once:
cargo install --locked --git https://github.com/rdbtCVS/horizon \
    --rev f1bb66f353cf67f2aa4665293fc75c8d91186fc7 cargo-horizon-mod

cd horizon/native
cargo horizon-mod build    # fetches the SDK into .horizon/sdk/ and packs the native .hmod
cargo test                 # host tests: FakeHost, dispatch_<hook>, spec files
cargo clippy --all-targets -- -D warnings

cd ..
./build.sh                 # both packages -> horizon/dist/
```

`build.sh` writes

- `dist/bottomless-pockets-horizon-native-<version>+mc26.3.hmod`: the sources and assets; packing
  compiles nothing. The real compile against the game happens in the launcher.
- `dist/bottomless-pockets-horizon-wasm-<version>+mc26.3.hmod`: built in
  `target/wasm-package/` (copy of `native/src` and `assets` beside `wasm/`'s manifests) with
  `cargo horizon-mod build --wasm`, which installs the pinned toolchain (Rust 1.99.1 with
  `rust-src`, wasm32) through rustup. The tool's own output is
  `target/wasm-package/target/horizon-mod/bottomless_pockets.hmod`.

`cargo horizon-mod check <file.hmod>` runs the registry's package checks on either file.

### What the tests cover

`cargo test` in `native/` (host tests, no game):

- `actions::tests`: take, take half, take into the inventory, store carried, store an inventory
  slot (Ctrl+click), drop (one, a stack, a refused toss), store slot (never
  result slots), store matching (Ctrl+double-click), store the main hand, limits, blacklist,
  auto-store rules and "inventory full", the pickup paths. Against a fake player (`PlayerSide`).
- `hook_tests`: the hooks as the game calls them (`with_mods` + `dispatch_register_commands`,
  `dispatch_run_mod_command`, `dispatch_register_configs`, `dispatch_config_loading`) on
  `mod_api::testing::FakeHost`: every `/pockets` and `/bottomlesspockets` usage and its level,
  the replies (status line, rules, auto-store), admin list/give/take/clear, `menu` (red line),
  `reload` (file read again, missing file = defaults), logout saves and login loads the same data.
- `server::tests`, `pocket_data`, `nbt_file::tests`: save files (gzip of a named NBT root, read
  back from real gzip streams with fixed and dynamic Huffman blocks), broken files kept aside,
  only changed data saved.
- `net::tests`: every payload round-trips; enum values are their Java ordinals.
- `client::cursor`, `client::tests`: the no-op click that resyncs the cursor (empty slot, full
  menu), the answer wait before the mod's own clicks.
- `client::geometry`, `client::sidebar::tests`: sidebar placement, hit testing, scrolling, widgets
  per tab, collapsed panel, drawing through a recording `DrawContext`, notices.
- `tests`: the core copy equals `rust/core`, `spec/config.json`, language files equal Java's.

What the fake host cannot run: real menus, cursors, item tags, tooltips and fonts. Those paths are
written against the API and type-checked, but only run in the game.

## Install

- **WebAssembly:** put `bottomless-pockets-horizon-wasm-….hmod` into `horizon-mods/` and enable it
  in `horizon-mods.txt` (or on the Mods page).
- **Native:** put `bottomless-pockets-horizon-native-….hmod` into `horizon-native-mods/` and build
  it in the launcher (it asks for permission to compile native code).

Like the Fabric mod it is needed on the client and the server (singleplayer: just once).
Clients or servers without it can still connect; the sidebar then stays hidden.

## Differences from the Fabric mod

Everything else (storage, limits, rules, tabs, sorting, search, sidebar, auto-store, commands,
config keys, save data, packets' fields and order, language files) follows the Java mod.

| Area | Fabric | Horizon | Why |
|---|---|---|---|
| Config screen | YACL screen, Mod Menu button, `/bottomlesspockets menu` | none; edit `config/bottomless_pockets.json` (written with the defaults on first start); `/bottomlesspockets menu` answers with a red line pointing to the commands and the file | no YACL/Mod Menu; the game reloads the file when it changes, so edits apply without a restart (`/bottomlesspockets reload` also reads it again) |
| Excluded screens | Java class names | menu type ids (`minecraft:furnace`, `minecraft:generic_9x3`, `minecraft:inventory` for your own inventory) | the API names screens by menu type, not class |
| Save file location (wasm only) | `<world>/data/bottomless_pockets/<uuid>.dat` | wasm: `<world>/horizon-mod-data/bottomless_pockets/<uuid>.dat`; native: the Java path | wasm has no file system, only the save's mod data folder. Native also reads the wasm location when the Java file is missing, so switching from wasm to native keeps the data |
| Save file compression | deflate | gzip with stored (uncompressed) blocks; reads compressed files | the SDK has no compressor and a crate needs a launcher lock; Java reads these files |
| Item stacks in packets | `ItemStack.STREAM_CODEC` | the stack's NBT (vanilla codec form) as bytes | payload codecs never see the game; only matters for a Fabric peer, which cannot connect to Horizon anyway |
| Pickup into the pockets | mixin around `Inventory.add` | rules: after vanilla's add, the stored items come back out of the inventory in the same tick; full inventory: the part that did not fit (partial-pickup hook), or the whole stack before the pickup when nothing fits | Horizon has hooks before the touch and after the add, not around it |
| Everything stored before a pickup | pickup animation and statistic | the item entity is removed, no animation or statistic | the hook can only remove the entity |
| Crafting table, merchant, anvil and other workstations | take/store work | Shift-take, Ctrl+click and Ctrl+double-click on inventory slots work; taking onto and storing from the cursor, and Ctrl+click on the workstation's own slots (crafting grid, anvil inputs, ...), do nothing | the API gives the server no menu handle for these (`container_menu` is `None`), so no cursor either; the inventory slots are reached as the player's inventory instead |
| Take onto and store from the cursor | the server moves the cursor stack and syncs it | the server moves the cursor stack; the client then sends one click that changes nothing (a Shift-click on an empty slot; with every slot full, a double-click on a full main inventory slot, which collects nothing then), and Horizon's answer to it sets the client's cursor (one round trip, as on Java) | Horizon does not send `SetCursorItem` for a mod's write to the cursor (only slot writes are synced), which left ghost stacks on the client's cursor; `Clone` would need no slot but the client refuses it outside creative mode |
| Drop key over the sidebar | the drop key as bound in Controls | always Q | the mod API answers `mapping()` only for movement, attack and use, so a mod cannot read the drop key's binding; the server throws through `PlayerRef::drop_stack` (`Player.drop`) |
| Result slots | `ResultSlot`, `FurnaceResultSlot`, `MerchantResultSlot`, `ResultContainer` | crafting result backing, or a slot that takes nothing in (`mayPlace` false) | no slot classes in the API |
| Search `#tag` | any part of a tag name (`#plank`) | whole tag names (`#planks`, `#minecraft:planks`) | the API cannot list an item's tags, only test one; rules (`#tag`) match exactly anyway |
| `$tooltip` search, tooltips | all tooltip lines | the item's standard lines, without other mods' additions | the API's tooltip read |
| P key message | overlay message from the client | action-bar message from the server | the client API has no overlay message |
| Sidebar requests | sent at once | sent on the next client tick (≤ 50 ms) | input hooks get a read-only host |
| Sidebar widgets | vanilla `EditBox` and `Button` | Horizon's widget set (vanilla sprites); tooltips and the search hint drawn by the mod | a mod cannot add vanilla widgets to a vanilla screen |
| JEI | JEI plugin | the screen exclusion-area hook, which every item-list mod on Horizon reads | |
| Commands | Brigadier; errors as command failures; results usable by `/execute store` | usages with typed arguments; errors as red feedback; no result value | the command API |
| Item names in command replies | translated on the server | the item's `item_name`/`custom_name` component, translated by the client | the server has no language |
| Admin inventory view | live chest view, every click works | left/right click swaps the cursor with the slot, Shift+click moves the stack to your inventory; refreshed every 10 ticks; no drag, number keys or double-click; your own inventory in that view does not react | clicks in a mod-opened menu move nothing; the mod moves items itself |
| Log messages | SLF4J | standard error | no logger in the API |

Checked in the game: the wasm package on Horizon nightly-2026-11-22 (`f1bb66f`) (singleplayer, driven through
`horizon-ctl`): store and take on the cursor (also with a full inventory, a completely full chest
and rapid clicks), Shift-take, Ctrl+click and Ctrl+double-click in the inventory, a chest and a
crafting table, Q and Ctrl+Q over the sidebar (and Q typed into the search), search, tabs, sorting, collapse, scrolling with 550+
item kinds, auto-store rules and "inventory full", the P key, every command, the admin view and
saving across restarts. The native package was not compiled by the launcher
(`horizon-launcher native-build`), only type-checked and tested on the host against the pinned SDK
crate.

Known Horizon behaviour the mod works around but cannot fix: a click that reaches the server in
the same tick as a mod's write to a slot makes Horizon take the written slot as known to the
client (`answer_click` records the whole menu as sent), so the client keeps the old stack there
until the next correction. The mod's own clicks wait for the server's answer to its last request
for that reason; a player's very quick click right after a sidebar action can still leave such a
ghost slot.
