# Shared test cases

These JSON files describe the behavior of the mod independently of the language.
The Java tests (`java/core`) and the Rust tests (`rust/core`) read the same files.
New cases go here first, then both implementations must pass them.

| File | Content |
|---|---|
| `storage.json` | Infinite storage: insert, take, limits per item and in total, overflow |
| `search.json` | Search and auto-store rules (syntax: [search.md](search.md)) |
| `sorting.json` | Sorting the sidebar: amount, name, recently added, mod |
| `tabs.json` | Tab assignment from tags and data components |
| `layout.json` | Sidebar placement and size in GUI pixels |
| `format.json` | Compact amounts in the sidebar grid (`1.2k`, `3.4M`) |
| `config.json` | Config file: default values, error handling |

Each file starts with a `description` of its fields.
