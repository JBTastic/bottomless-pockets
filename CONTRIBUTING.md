# Contributing to Bottomless Pockets

Bottomless Pockets is one mod in two implementations: a Fabric mod in Java (`java/`) and a
Horizon mod in Rust (`horizon/`). Both share their core logic through language-independent test
cases (`spec/`). A change to the behaviour should reach both, with the same test cases.

## Prerequisites

- **JDK 25.** Gradle itself is downloaded by the wrapper (`java/gradlew`).
- **Rust** (stable, with `cargo`) for `rust/` and the Horizon host tests.
- **Xvfb** (`xvfb-run`) for the client game tests, which must never open a window on your desktop.
- **rustup**, only to build the Horizon WebAssembly package: `cargo horizon-mod build --wasm`
  installs the SDK's pinned toolchain (Rust 1.99.1 with `rust-src` and `wasm32-unknown-unknown`)
  through it.
- **`cargo-horizon-mod`** of the pinned Horizon build, and the SDK mirror (see
  [Building](#building)).

## Building

### Fabric mod

```bash
cd java
./gradlew build
```

The jar is `java/build/libs/bottomless-pockets-fabric-<version>+mc<minecraft>.jar`. It contains
`core` as a nested jar.

### Horizon packages

```bash
# once: cargo-horizon-mod of the pinned Horizon build (see "Horizon pin")
cargo install --locked --git https://github.com/rdbtCVS/horizon \
    --rev f1bb66f353cf67f2aa4665293fc75c8d91186fc7 cargo-horizon-mod
export HORIZON_SDK_BASE=https://horizon-mirror.nikitagrimm.de

(cd horizon/native && cargo horizon-mod build)   # fetches the SDK into .horizon/sdk/, packs the native .hmod
horizon/build.sh                                 # both .hmod files -> horizon/dist/
for f in horizon/dist/*.hmod; do cargo horizon-mod check "$f"; done
```

`build.sh` writes `bottomless-pockets-horizon-native-<version>+mc<game>.hmod` (the sources;
packing compiles nothing, the player's launcher compiles them) and
`bottomless-pockets-horizon-wasm-<version>+mc<game>.hmod` (`mod.wasm`, compiled here in
`horizon/target/wasm-package/` from a copy of `native/src` and `native/assets` beside the
manifests in `horizon/wasm/`).

## Running the tests

```bash
cd java
./gradlew build                  # JUnit (java/core, against spec/) + server game tests
env -u WAYLAND_DISPLAY SDL_VIDEODRIVER=x11 xvfb-run -a ./gradlew --no-daemon runClientGameTest
cd ..
(cd rust && cargo test --locked)                 # Rust core against spec/
(cd horizon/native && cargo test --locked)       # Horizon host tests (needs the fetched SDK)
```

- **JUnit** (`java/core`): the game-independent logic, no Minecraft needed. Runs in seconds.
- **Server game tests** (`fabric-gametest`, `java/src/gametest`): a real world without graphics,
  part of `./gradlew build`: storing, saving and loading, auto-store on pickup, the command tree.
- **Client game tests** (`fabric-client-gametest-api-v1`): start a real client (with JEI in the
  dev environment), open screens, click the sidebar and take screenshots. Run them **only** with
  the command above. Minecraft uses SDL, which picks Wayland whenever `WAYLAND_DISPLAY` is set
  and then opens the game window on the real desktop, even under xvfb; the command removes it and
  forces X11, and `java/build.gradle` does the same for the client test tasks. Screenshots end
  up in `java/build/run/clientGameTest/screenshots/`.
- **Rust core** (`rust/core/tests`): the same `spec/*.json` cases as JUnit.
- **Horizon host tests** (`horizon/native`): actions, hooks through Horizon's `mod_api::testing`,
  save files, payloads, the sidebar, and a check that the core copy equals `rust/core`.
  What they cover: [horizon/README.md](horizon/README.md#what-the-tests-cover).

Before a pull request, also run clippy as CI does:
`cargo clippy --locked --all-targets -- -D warnings` in `rust/` and in `horizon/native/`.

The README screenshots come from `ScreenshotClientGameTest` (in `java/`):

```bash
BP_SCREENSHOTS=$PWD/../docs/images env -u WAYLAND_DISPLAY SDL_VIDEODRIVER=x11 xvfb-run -a -s "-screen 0 1280x720x24" ./gradlew --no-daemon runClientGameTest
```

## Project layout

```
java/            the Fabric mod (Gradle, Loom)
  core/          game-independent logic: storage, search and rules, sorting, tabs, layout, config (JUnit)
  src/main/      the mod: pockets, actions, auto-store mixin, commands, config file, payloads
  src/client/    sidebar, notices, config screen (YACL), Mod Menu entry, JEI plugin
  src/gametest/  server and client game tests
rust/core/       the same core logic in Rust, a 1:1 port of java/core
horizon/         the Horizon mod (see horizon/README.md)
  native/        the only copy of the mod's code, and its host tests; src/core/ = copy of rust/core
  wasm/          the WebAssembly package's manifests; build.sh copies the sources in
spec/            shared test cases (JSON), read by the Java and the Rust tests
docs/images/     README images
```

`spec/` describes the behaviour independently of the language (see [spec/README.md](spec/README.md)).
New shared behaviour gets its test cases there first; then both `java/core` and `rust/core` must
pass them. `horizon/native/src/core/` is a verbatim copy of `rust/core/src` (except
`config_codec.rs`), because a Horizon package must build from its own folder; after changing
`rust/core`, copy the files over. The host test `tests::core_sync` fails while they differ.

## Design notes

- **Server authoritative.** The items live on the server, so the jar must be installed there.
  The client only sends intents ("take a stack of X"); the server checks them and sends the
  new contents back. Clients without the mod can join, they just see no sidebar.
- **Storage:** one file per player and world, `<world>/data/bottomless_pockets/<uuid>.dat`, so
  admins can back it up or edit it for offline players. Amounts are `long`, overflows are caught,
  and no take ever exceeds the maximum stack size.
- **Never store from result slots** (crafting, furnace, trading): only from slots that allow
  taking (`mayPickup`), which prevents duplication.
- **Vanilla clicks stay vanilla.** Shift-click and double-click keep their meaning; the mod only
  adds Ctrl+click and Ctrl+double-click.
- **Search is lenient, rules are exact.** The search matches substrings; auto-store rules act in
  the background on the server and match exactly ([spec/search.md](spec/search.md)).
- **Tabs** are assigned through tags and data components, so items from other mods fit in.

## Code style

- Keep the Java and the Rust core in step: same names, same structure, same `spec/` cases.
- Java: tabs for indentation.
- Rust: rustfmt style; `cargo clippy --all-targets -- -D warnings` must pass.
- Comments, commit messages and documentation in English. User-facing texts go into the language
  files (`en_us.json` and `de_de.json`; the Horizon package has its own copies, and a host test
  checks they equal Java's).
- Write the test first: a failing case in `spec/`, JUnit or a game test, then the code.

## Horizon pin

Horizon has no stable mod ABI: a package is made for one Horizon build, its **pin**. The pin is
the full commit sha in:

| File | Key | Read by |
|---|---|---|
| `horizon/native/horizon-mod.toml` | `[native] horizon` | the launcher, which compiles the native package for this build |
| `horizon/wasm/Cargo.toml` | `sdk` under `[package.metadata.horizon]` | `cargo horizon-mod build --wasm` |

The workflows read the pin from `horizon/native/horizon-mod.toml`, build `cargo-horizon-mod`
from that commit, and fail when a `Cargo.toml` pins another build. Every release names the
build its `.hmod` files are made and tested for; newer builds usually work, older ones are not
supported ([horizon/README.md](horizon/README.md#horizon-version)).

To move the pin (`<build>` is `nightly-YYYY-MM-DD`, `nightly` or a commit sha):

```bash
(cd horizon/native && cargo horizon-mod update --horizon <build>)   # prints what the move breaks
(cd horizon/wasm && cargo horizon-mod update --horizon <build>)
```

Then install `cargo-horizon-mod` of the new commit (`cargo install ... --rev <sha>`), update
that sha in [Building](#horizon-packages), run all tests, check the mod in the game, and name the
new build in the CHANGELOG entry of the next release. The version that drops the cursor
workaround ([horizon/README.md](horizon/README.md#the-cursor-workaround)) needs the Horizon build
with the fix: its CHANGELOG entry and the README's "Horizon build" section must say so.

## Releases

1. Set the new version `X.Y.Z` in `java/gradle.properties` (`mod_version`),
   `horizon/native/horizon-mod.toml` and `horizon/wasm/horizon-mod.toml` (`version`).
2. Add a section `## [X.Y.Z] - YYYY-MM-DD` to `CHANGELOG.md`, with the Minecraft line and
   `Horizon build: nightly-<date> (<short sha>)` below the heading, and update the download table
   in `README.md`.
3. Commit, then create a **signed** tag and push it:
   `git tag -s vX.Y.Z -m "Release X.Y.Z" && git push origin vX.Y.Z`.
   Release tags are signed with the maintainer's GPG key (`3683A1222399FD44`, also on the
   maintainer's GitHub account); commits are not. Check a tag with `git tag -v vX.Y.Z`.

Pushing the tag runs `.github/workflows/release.yml`. It checks that the tag matches all three
versions and that the CHANGELOG has the section, runs the tests, builds the jar and both `.hmod`
files, and publishes a GitHub release titled *"Bottomless Pockets X.Y.Z for Minecraft A.B"*. The
notes list the three files, the Horizon build (read from the pin), the Fabric requirements, the
Horizon install notes and the CHANGELOG section. `build.yml` builds and tests every push and pull
request.

If the Horizon job cannot run in CI, build the `.hmod` files by hand
(`HORIZON_SDK_BASE=https://horizon-mirror.nikitagrimm.de horizon/build.sh`) and attach them:
`gh release upload vX.Y.Z horizon/dist/*.hmod`.

Every release also gets `SHA256SUMS.txt` and, while the repository is public, a build provenance
attestation (`gh attestation verify <file> --repo JBTastic/bottomless-pockets`). The release notes explain both to
players under "Verify your download".

## Bugs and pull requests

- **Bugs:** open an issue with the mod version and file (Fabric jar, Horizon wasm or native),
  the Minecraft version, for Horizon the Horizon build, other installed mods, steps to
  reproduce, and the log (`logs/latest.log` on Fabric).
- **Pull requests:** keep them focused, against `main`. Add or update tests (in `spec/` for
  shared behaviour), keep Java and Rust in step, run all tests above, and describe changes that
  players notice in `CHANGELOG.md`. CI must be green.
