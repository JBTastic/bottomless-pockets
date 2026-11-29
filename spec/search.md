# Spezifikation: Suche und Auto-Einlagern-Regeln

Gilt für die Java- und die Rust-Version. Testfälle: [search.json](search.json).
Beide Implementierungen müssen alle Fälle bestehen.

## Gemeinsame Grundlagen

- Jedes Item hat eine **ID** `namespace:pfad` (z. B. `minecraft:oak_planks`), einen
  **Anzeigenamen** (in der Client-Sprache; ein umbenanntes Item hat seinen eigenen Namen),
  eine Liste von **Tags** (`namespace:pfad`) und **Tooltip-Zeilen** (inkl. Verzauberungen).
- Groß-/Kleinschreibung spielt nie eine Rolle.
- Wildcard `*` steht für beliebig viele Zeichen (auch keine). Ein Wildcard-Muster muss das
  **ganze** Ziel treffen. Enthält das Muster `:`, wird gegen die volle ID geprüft,
  sonst nur gegen den Pfad.

## Suche (großzügig)

Die Eingabe wird an Leerzeichen getrennt. **Alle** Begriffe müssen passen (UND).
Leere Eingabe = alles.

| Begriff | Passt, wenn … |
|---|---|
| `text` | Anzeigename **oder** ID-Pfad `text` enthält |
| `@text` | Namespace `text` enthält (`@crea` → Create) |
| `#text` | irgendein Tag `text` enthält (`#plank` → `minecraft:planks`) |
| enthält `*` | Wildcard-Muster trifft (siehe oben) |
| `$text` | irgendeine Tooltip-Zeile `text` enthält (nur Client) |
| `-begriff` | `begriff` (beliebiger Typ oben) **nicht** passt |

## Regeln für Auto-Einlagern (genau)

Regeln wirken dauerhaft im Hintergrund auf dem Server. Deshalb wird **genau** verglichen,
nicht per Teilstring (Vorschlag F16b, noch nicht endgültig).

| Regel | Passt, wenn … |
|---|---|
| `ns:pfad` | ID ist genau diese |
| `pfad` | wie `minecraft:pfad` |
| `#ns:pfad` / `#pfad` | Item hat genau diesen Tag (ohne Namespace: `minecraft`) |
| `@ns` | Namespace ist genau `ns` |
| enthält `*` | Wildcard-Muster trifft (siehe oben) |
| `$…`, `-…`, Leerzeichen | **ungültig** (Fehlermeldung beim Hinzufügen) |
| `!regel` | Ausnahme, nur falls F16 so entschieden wird |

Modus (global pro Spieler und Welt): **Whitelist** = eingelagert wird, was eine Regel trifft.
**Blacklist** = eingelagert wird, was keine Regel trifft.

Ein als Geister-Item hinzugefügtes Item wird intern zur Regel mit seiner genauen ID.
