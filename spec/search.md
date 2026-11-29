# Specification: search and auto-store rules

Applies to the Java and the Rust version. Test cases: [search.json](search.json).
Both implementations must pass all cases.

## Common basics

- Every item has an **ID** `namespace:path` (e.g. `minecraft:oak_planks`), a
  **display name** (in the client language; a renamed item has its own name),
  a list of **tags** (`namespace:path`) and **tooltip lines** (incl. enchantments).
- Case never matters.
- The wildcard `*` stands for any number of characters (including none). A wildcard pattern must match the
  **whole** target. If the pattern contains `:`, it is checked against the full ID,
  otherwise only against the path.

## Search (lenient)

The input is split at spaces. **All** terms must match (AND).
Empty input = everything.

| Term | Matches if … |
|---|---|
| `text` | display name **or** ID path contains `text` |
| `@text` | namespace contains `text` (`@crea` → Create) |
| `#text` | any tag contains `text` (`#plank` → `minecraft:planks`) |
| contains `*` | wildcard pattern matches (see above) |
| `$text` | any tooltip line contains `text` (client only) |
| `-term` | `term` (any type above) does **not** match |

## Auto-store rules (exact)

Rules act permanently in the background on the server. That is why they are compared **exactly**,
not by substring (decision F16b).

| Rule | Matches if … |
|---|---|
| `ns:path` | ID is exactly this |
| `path` | same as `minecraft:path` |
| `#ns:path` / `#path` | item has exactly this tag (without namespace: `minecraft`) |
| `@ns` | namespace is exactly `ns` |
| contains `*` | wildcard pattern matches (see above) |
| `$…`, `-…`, spaces | **invalid** (error message when adding) |
| `!rule` | exception (see below); `!` alone, `!!…` and `!` before an invalid rule are invalid |

### Rule list and mode

An item is **listed** if it matches at least one normal rule **and** no
`!` exception. The mode applies globally per player and world:

- **Whitelist:** what is listed gets stored.
- **Blacklist:** what is **not** listed gets stored.

Examples: whitelist `*_planks` + `!oak_planks` = all planks except oak.
Blacklist `@minecraft` + `!#planks` = everything from mods plus vanilla planks.
A list consisting only of exceptions lists nothing.

An item added as a ghost item internally becomes a rule with its exact ID.
Rules only compare the ID, not data components: `!oak_planks` also matches
renamed oak planks.
