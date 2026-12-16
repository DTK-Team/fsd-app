# Split manifest.json (BoardMeta) and document.json inside .fsd archive

An `.fsd` file separates `manifest.json` (**BoardMeta**) from `document.json` (**BoardDocument**), and only merges them into **BoardSnapshot** in the Rust-to-Vue IPC layer when opening a board.

- **Considered Options**: Single monolithic JSON file containing both metadata and all `ShapeNode` entries; rejected because the Home screen needs to list many boards quickly without parsing potentially large node arrays or snapshot histories.
- **Consequences**: `manifest.json` is the single source of truth for `BoardMeta`, `document.json` never duplicates `id` or `title`, and `schemaVersion` validation can fail fast on `manifest.json` before reading `document.json`.
