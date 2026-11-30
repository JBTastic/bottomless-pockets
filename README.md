<p align="center"><img src="docs/images/icon.png" width="96" alt="Bottomless Pockets icon"></p>

<h1 align="center">Bottomless Pockets</h1>

<p align="center">
An infinite extra inventory for survival, right next to every chest, furnace and crafting table.<br>
<b>Minecraft 26.3</b> · Fabric and Horizon · client + server
</p>

<p align="center">
<a href="../../releases/latest"><img alt="Latest release" src="https://img.shields.io/badge/download-latest%20release-2ea44f"></a>
<img alt="Minecraft 26.3" src="https://img.shields.io/badge/Minecraft-26.3-62b47a">
<img alt="Fabric" src="https://img.shields.io/badge/loader-Fabric-dbd0b4">
<img alt="Horizon" src="https://img.shields.io/badge/Horizon-wasm%20%7C%20native-5b6ee1">
<img alt="MIT license" src="https://img.shields.io/badge/license-MIT-blue">
</p>

![The sidebar next to a chest](docs/images/sidebar.png)

Open any container and your bottomless pockets sit beside it: every item kind you ever put in,
in any amount. Search it, sort it, take a stack out with a click. Let auto-store pick up the
cobblestone and planks for you while you mine and build.

## Download

Every release has three files. Pick the one for your game:

| Minecraft | Game / loader | File | For |
|---|---|---|---|
| **26.3** | Fabric (Java edition) | `bottomless-pockets-fabric-X.Y.Z+mc26.3.jar` | Minecraft Java Edition with Fabric |
| **26.3** | [Horizon](#horizon), WebAssembly | `bottomless-pockets-horizon-wasm-X.Y.Z+mc26.3.hmod` | Horizon players: **recommended** |
| **26.3** | [Horizon](#horizon), native | `bottomless-pockets-horizon-native-X.Y.Z+mc26.3.hmod` | Horizon, compiled by your launcher |

| Mod version | Minecraft | Horizon build | Download |
|---|---|---|---|
| **1.1.0** (latest) | 26.3 | nightly-2026-11-22 (`f1bb66f`) | [v1.1.0](../../releases/tag/v1.1.0): jar, wasm, native |
| 1.0.0 | 26.3 | nightly-2026-11-22 (`f1bb66f`) | [v1.0.0](../../releases/tag/v1.0.0): jar, wasm, native |

Every release is titled *"Bottomless Pockets X.Y.Z for Minecraft A.B"* and the file names contain
the Minecraft version (`…+mc26.3.jar` / `…+mc26.3.hmod`), so you can always pick the newest file
for your game version from the [releases page](../../releases). Changes are listed in
[CHANGELOG.md](CHANGELOG.md).

### Horizon build

Horizon build: **nightly-2026-11-22** (`f1bb66f`).

Each Horizon file is made and tested for the Horizon build named in its release (and in the
table above). Newer Horizon builds usually work too; older builds are not supported. Details:
[horizon/README.md](horizon/README.md#horizon-version).

The Horizon version works around a Horizon bug (a mod's changes to the cursor stack don't reach
the client). Once Horizon fixes it, a future version of Bottomless Pockets drops the workaround
and needs a Horizon build with the fix; its release notes will say so.

### Required mods (Fabric)

| Mod | Needed | Where |
|---|---|---|
| [Fabric Loader](https://fabricmc.net/use/installer/) 0.20.1+ | yes | client + server |
| [Fabric API](https://modrinth.com/mod/fabric-api) | yes | client + server |
| [YetAnotherConfigLib (YACL)](https://modrinth.com/mod/yacl) 3.9.7+ | yes | client + server |
| [Mod Menu](https://modrinth.com/mod/modmenu) | optional | client (config button in the mod list) |
| [JEI](https://modrinth.com/mod/jei) | optional | client (works together: its item list moves out of the way) |

Always pick the version of each mod that matches your Minecraft version. Horizon needs no other
mods.

## Installation

### Fabric

1. Install [Fabric Loader](https://fabricmc.net/use/installer/) for Minecraft 26.3.
2. Put `bottomless-pockets-fabric-….jar`, Fabric API and YACL into your `mods` folder
   (`.minecraft/mods`, or the `mods` folder of your launcher instance).
3. Start the game. In singleplayer that's all.

**Servers:** the items live on the server, so the jar (plus Fabric API and YACL) must be in the
server's `mods` folder too. Players without the mod can still join, they just don't see the
sidebar. On a server without the mod the sidebar stays hidden.

### Horizon

[Horizon](https://github.com/rdbtCVS/horizon) is Minecraft 26.3 rewritten in Rust, with its own
mod format (`.hmod`). Bottomless Pockets comes in two Horizon variants with the same features;
install **one** of them (both have the mod id `bottomless_pockets`):

- **WebAssembly (recommended):** put `bottomless-pockets-horizon-wasm-….hmod` into the
  `horizon-mods/` folder of your Horizon instance and enable it in `horizon-mods.txt` (or on the
  Mods page). Nothing is compiled; the mod runs sandboxed.
- **Native:** put `bottomless-pockets-horizon-native-….hmod` into `horizon-native-mods/` and build
  it in the Horizon launcher (it compiles the mod against your game; it asks you to trust native
  code, since a native mod runs unsandboxed).

As with Fabric, install the same variant on a server. The Horizon version behaves like the Fabric one, with a
few differences (no config screen: edit `config/bottomless_pockets.json`, which reloads on its own;
no take/store in crafting tables and other workstations; …), all listed in
[horizon/README.md](horizon/README.md#differences-from-the-fabric-mod).

## How it works

Open any container screen (chest, furnace, crafting table, your own inventory) and the sidebar
sits next to it. Click to take and store items; all keys and clicks are listed under
[Controls](#controls).

**Search:** `oak` (name or ID), `@create` (mod), `#planks` (tag), `*_log` (wildcard),
`$sharpness` (tooltip text, e.g. enchantments), `-dirt` (exclude). Several terms must all match.

**Tabs:** All · Blocks · Tools · Weapons · Armor · Food & Potions · Enchanted Books · Auto-Store.

<table><tr>
<td><img src="docs/images/tab-blocks.png" alt="Blocks tab, sorted by name"></td>
<td><img src="docs/images/auto-store.png" alt="Auto-store rules"></td>
</tr><tr>
<td align="center">Blocks tab, sorted by name</td>
<td align="center">Auto-store rules</td>
</tr></table>

### Auto-store

Items you pick up from the ground can go straight into your pockets:

- In the **Auto-Store** tab, put an item on the list (you keep the item) or type a rule and
  press **+** / Enter: `minecraft:dirt` or `dirt`, `#minecraft:planks` (tag), `*_planks`
  (wildcard), `@create` (everything from a mod), and `!oak_planks` for exceptions.
  Click a rule to remove it.
- **W/B** switches between *whitelist* (store what the rules list) and *blacklist* (store
  everything except that).
- When your inventory is **full**, everything you pick up is stored anyway (can be turned off).
- **P** toggles auto-store on and off. A small list at the bottom right shows what was stored.

![What auto-store just put away](docs/images/notices.png)

Blocks you break still drop as usual; auto-store takes them when you pick them up.
Your bottomless pockets are kept when you die.

## Configuration

`/pockets` commands, the config screen and `config/bottomless_pockets.json`. Open the config
screen with **`/bottomlesspockets menu`** or through **Mod Menu** (Fabric only):

- **Sidebar:** on/off, left or right side, store key (Ctrl/Alt/Shift), notices, screens where
  the sidebar should not appear.
- **Server:** limit per item and in total (0 = none), a *never store* list (rules, e.g.
  `#minecraft:shulker_boxes`), store everything when the inventory is full.

![Config screen](docs/images/config.png)

### Commands

| Command | Who | Effect |
|---|---|---|
| `/pockets` | everyone | what you have stored, auto-store on/off and the rule mode |
| `/pockets store` | everyone | store the item in your hand |
| `/pockets autostore [on\|off]` | everyone | show or switch auto-store |
| `/pockets rules` · `rule add\|remove <rule>` · `mode whitelist\|blacklist` | everyone | auto-store rules |
| `/bottomlesspockets menu` | everyone | open the config screen (needs the mod on the client; Fabric only) |
| `/bottomlesspockets reload` | OP | reload the config file |
| `/bottomlesspockets list\|clear <player>` | OP | look at / empty someone's pockets |
| `/bottomlesspockets give\|take <player> <item> <count>` | OP | add / remove items |
| `/bottomlesspockets inventory <player>` | OP | open the player's normal inventory |

Data is stored per world in `<world>/data/bottomless_pockets/<player-uuid>.dat`, so admins can
back up or edit it, also for offline players. (Horizon's WebAssembly version keeps the same files
in `<world>/horizon-mod-data/bottomless_pockets/`.)

## Controls

| Action | How |
|---|---|
| Take a stack | left-click an item in the sidebar |
| Take half a stack | right-click |
| Take straight into your inventory | Shift + click |
| Store what's on the cursor | click anywhere on the sidebar grid |
| Store a stack from a slot | **Ctrl** + click the slot (key configurable) |
| Store all stacks of that item | **Ctrl** + double-click |
| Drop one of an item | **Q** (the drop key) over it in the sidebar |
| Drop a stack of an item | **Ctrl + Q** over it |
| Scroll | mouse wheel over the sidebar |
| Switch tab | tab button (Shift-click: backwards) |
| Sort | sort button: amount → name → recently added → mod (Shift-click: reverse) |
| Collapse / expand | – / + button |

## Building from source

### Fabric

Requirements: **JDK 25** (Gradle itself is downloaded by the wrapper).

```bash
git clone https://github.com/JBTastic/bottomless-pockets.git
cd bottomless-pockets/java
./gradlew build
```

The mod is then in `java/build/libs/bottomless-pockets-fabric-<version>+mc<minecraft>.jar`.

### Horizon

Requirements: Rust, rustup and `cargo-horizon-mod` built from the Horizon commit the mod pins
(see [horizon/README.md](horizon/README.md#horizon-version)):

```bash
cargo install --locked --git https://github.com/rdbtCVS/horizon \
    --rev f1bb66f353cf67f2aa4665293fc75c8d91186fc7 cargo-horizon-mod
export HORIZON_SDK_BASE=https://horizon-mirror.nikitagrimm.de
(cd horizon/native && cargo horizon-mod build)   # fetches the SDK, packs the native .hmod
horizon/build.sh                                 # both .hmod files -> horizon/dist/
```

## Tests

```bash
cd java
./gradlew build      # unit tests (JUnit) + server game tests
# client game tests in a virtual display, never on the desktop (Linux, needs xvfb):
env -u WAYLAND_DISPLAY SDL_VIDEODRIVER=x11 xvfb-run -a ./gradlew --no-daemon runClientGameTest
# the same with the finished jar and its dependencies:
env -u WAYLAND_DISPLAY SDL_VIDEODRIVER=x11 xvfb-run -a ./gradlew --no-daemon runProductionClientGameTest
cd ..
(cd rust && cargo test)                          # core logic against spec/
(cd horizon/native && cargo test)                # Horizon host tests (incl. core copy = rust/core)
```

Minecraft uses SDL, which picks Wayland whenever `WAYLAND_DISPLAY` is set and then opens the game
window on the real desktop, even under xvfb. The commands above remove it and force X11, and
`java/build.gradle` does the same for both client test tasks.

README screenshots are made by a client game test:
`BP_SCREENSHOTS=$PWD/../docs/images env -u WAYLAND_DISPLAY SDL_VIDEODRIVER=x11 xvfb-run -a -s "-screen 0 1280x720x24" ./gradlew --no-daemon runClientGameTest`
(in `java/`).

## Project layout

`java/` is the Fabric mod (`core/` = game-independent logic: search, rules, storage, sorting,
`src/` = the mod, `src/gametest/` = game tests), `rust/core/` is the same core logic in Rust,
`horizon/` is the Horizon mod (`native/` = the source, with a copy of `rust/core`, and its tests,
`wasm/` = the manifests of the WebAssembly package, filled by `horizon/build.sh`), `spec/` holds
language-independent test cases (JSON) that the Java and Rust tests run against, `docs/` has the
design notes ([PLAN.md](docs/PLAN.md), [TESTING.md](docs/TESTING.md)).

Releases are built by GitHub Actions: pushing a tag `vX.Y.Z` (matching `mod_version` in
`java/gradle.properties`, `version` in both `horizon/*/horizon-mod.toml` and a section in
`CHANGELOG.md`) builds, tests and publishes the release with all three files.

## Credits

Ideas from [Endless Inventory](https://github.com/kwwsyk/Endless-Inventory) by Kay_Zhang (MIT)
and [Infinite Inventory Enhanced](https://github.com/robsterad/infinite-inventory-mod) by
robsterad. No code was copied from either.

## License

[MIT](LICENSE)
