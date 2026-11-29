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
nicht per Teilstring (Entscheidung F16b).

| Regel | Passt, wenn … |
|---|---|
| `ns:pfad` | ID ist genau diese |
| `pfad` | wie `minecraft:pfad` |
| `#ns:pfad` / `#pfad` | Item hat genau diesen Tag (ohne Namespace: `minecraft`) |
| `@ns` | Namespace ist genau `ns` |
| enthält `*` | Wildcard-Muster trifft (siehe oben) |
| `$…`, `-…`, Leerzeichen | **ungültig** (Fehlermeldung beim Hinzufügen) |
| `!regel` | Ausnahme (siehe unten); `!` allein, `!!…` und `!` vor ungültiger Regel sind ungültig |

### Regelliste und Modus

Ein Item ist **gelistet**, wenn es mindestens eine normale Regel trifft **und** keine
`!`-Ausnahme. Der Modus gilt global pro Spieler und Welt:

- **Whitelist:** eingelagert wird, was gelistet ist.
- **Blacklist:** eingelagert wird, was **nicht** gelistet ist.

Beispiele: Whitelist `*_planks` + `!oak_planks` = alle Bretter außer Eiche.
Blacklist `@minecraft` + `!#planks` = alles aus Mods plus Vanilla-Bretter.
Eine Liste nur aus Ausnahmen listet nichts.

Ein als Geister-Item hinzugefügtes Item wird intern zur Regel mit seiner genauen ID.
Regeln vergleichen nur die ID, keine Datenkomponenten: `!oak_planks` trifft auch
umbenannte Eichenbretter.
