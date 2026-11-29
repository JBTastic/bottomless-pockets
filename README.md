# survival-infinite-inventory (Arbeitsname)

Ein unendliches Zusatzinventar für Survival, als Seitenleiste an jedem Container-Bildschirm.

- **Phase 1:** Java-Mod für Minecraft 26.3, nur Fabric (Ordner `java/`).
- **Phase 2 (später):** Rust-Port für den Horizon-Launcher (Ordner `rust/`).

## Aufbau

```
docs/   Plan, Fragen, Konzept (für beide Versionen)
spec/   gemeinsame Testfälle (JSON), gegen die Java- und Rust-Tests laufen
java/   Fabric-Mod (Gradle)
rust/   Horizon-Mod (cargo), kommt in Phase 2
```

Ein Branch `main`; Releases getrennt per Tag (`java-v1.0.0`, `rust-v1.0.0`).

Status: Planung, noch kein Code.

- [docs/PLAN.md](docs/PLAN.md): Feature-Umfang, Architektur, Meilensteine
- [docs/FRAGEN.md](docs/FRAGEN.md): offene Entscheidungen
- [docs/REFERENZEN.md](docs/REFERENZEN.md): Features der Referenz-Mods (am Quellcode geprüft)
- [docs/TESTEN.md](docs/TESTEN.md): automatisches Testen (Fabric und Horizon)

## Credits

Ideen (und ggf. später Code-Teile) aus
[Endless Inventory](https://github.com/kwwsyk/Endless-Inventory) von Kay_Zhang
(MIT, Copyright (c) 2025 Endless Inventory project). Übernommene Teile werden
mit Herkunft und Lizenztext gekennzeichnet.

Weitere Inspiration: [Infinite Inventory Enhanced](https://github.com/robsterad/infinite-inventory-mod)
von robsterad (nur Ideen, kein Code übernommen, da die Lizenzangaben widersprüchlich sind).
