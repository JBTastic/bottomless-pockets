# Bottomless Pockets

An infinite extra inventory for survival, shown as a sidebar on every container screen.

- **Phase 1:** Java mod for Minecraft 26.3, Fabric only (folder `java/`).
- **Phase 2 (later):** Rust port for the Horizon launcher (folder `rust/`).

## Layout

```
docs/   plan, questions, concept (for both versions)
spec/   shared test cases (JSON) that the Java and Rust tests run against
java/   Fabric mod (Gradle)
rust/   Horizon mod (cargo), coming in phase 2
```

A single branch `main`. One shared release tag `vX.Y.Z` per release; every release contains the
Fabric jar and, once it exists, the Horizon mod (`.hmod`).

Status: planning, no code yet.

- [docs/PLAN.md](docs/PLAN.md): feature scope, architecture, milestones
- [docs/QUESTIONS.md](docs/QUESTIONS.md): open decisions
- [docs/REFERENCES.md](docs/REFERENCES.md): features of the reference mods (checked against the source code)
- [docs/TESTING.md](docs/TESTING.md): automated testing (Fabric and Horizon)

## Credits

Ideas (and possibly code parts later) from
[Endless Inventory](https://github.com/kwwsyk/Endless-Inventory) by Kay_Zhang
(MIT, Copyright (c) 2025 Endless Inventory project). Adopted parts will be
marked with their origin and license text.

Further inspiration: [Infinite Inventory Enhanced](https://github.com/robsterad/infinite-inventory-mod)
by robsterad (ideas only, no code adopted, because the license information is contradictory).
