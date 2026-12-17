# AGENTS.md

## Project & MVP scope

- **FSD**: Local-first & P2P collaborative wireframe desktop app (**Tauri**: **Vue** frontend + **Rust** backend, Apache 2.0).
- **MVP v1 in-scope**:
  - 7 components only: `frame`, `rect`, `text`, `button`, `input`, `image`, `navbar`.
  - Local-first storage (offline-capable, crash-safe), `.fsd` ZIP export/import (`manifest.json` with `schemaVersion`, `document.json`, `assets/`).
  - P2P Room/Mesh + CRDT sync (no central server, `joinCode` auth/discovery, `Can view` / `Can edit` roles, cursor `< 100ms` / data `< 1s` / LAN `< 50ms`).
  - Vietnamese IME (`Telex` / `VNI`), Hybrid Undo/Redo + Snapshot history, PDF export, Dark Mode, Tauri Updater (`minisign`).
- **Out of scope for v1**: `select`, `checkbox`, `sidebar`, `table`, `line`, MCP server, mobile, Linux/macOS Intel, paid code signing. Target platforms: Windows & macOS Apple Silicon.

## Engineering & code quality

Apply pragmatic senior-engineer standards to every change:

1. **Scope first**: inspect relevant callers, types, tests, and configs before editing; fix shared root causes rather than patching symptoms.
2. **Simplest complete solution (YAGNI)**: omit unrequested features; reuse existing helpers, standard library, and installed dependencies before adding abstractions or new packages.
3. **Explicit clean code**: use precise names, single-purpose functions, shallow control flow with early returns, explicit error paths, and named constants instead of magic values; comment only non-obvious *why*.
4. **Rust & data integrity**: return typed `Result` errors and keep Tauri IPC commands thin; guard local-first persistence, `.fsd` ZIP/`schemaVersion` compatibility, CRDT merge invariants, and `Can view` write-blocking against crashes and race conditions.
5. **Vue & canvas UX**: keep components focused on UI and extract canvas/state logic into composables or stores; preserve Vietnamese IME (`Telex`/`VNI`) composition events and smooth rendering at `>= 200` elements.
6. **Verify before finishing**: add focused tests for non-trivial logic (CRDT conflict/merge, `.fsd` round-trip, permissions, crash safety) and run relevant checks (`cargo test`, `cargo clippy`, frontend lint/typecheck/tests when present); report any unverified checks explicitly.

## Agent skills

### Issue tracker

Issues live in Linear under team `FSD app` (`DRA`), project `FSD MVP (v1)`, managed via the `linear_linear` MCP tools. See `docs/agents/issue-tracker.md`.

### Triage labels

Canonical 5-role triage vocabulary (`needs-triage`, `needs-info`, `ready-for-agent`, `ready-for-human`, `wontfix`). See `docs/agents/triage-labels.md`.

### Domain docs

Single-context layout (`GLOSSARY.md` and `docs/adr/` at the repo root). See `docs/agents/domain.md`.

### Data Contract (Single Source of Truth)

Shared `.fsd` schemas and IPC contracts live in `schemas/` (`manifest.schema.json`, `document.schema.json`), `crates/fsd-contract/` (Rust `serde`), and `packages/contract/` (TypeScript types). Frontend and backend must import from these contracts instead of redefining duplicate types.

### Module Ownership (Conflict Avoidance)

Keep `src/App.vue` and `src-tauri/src/lib.rs` thin (wiring only) and place feature code in each owner's directory:
- **Văn Đạt**: `crates/fsd-contract/`, `src-tauri/src/storage/`, `.github/workflows/`
- **Minh Khoa**: `src/components/canvas/`, `src/composables/`
- **Thư Lâm**: `src/components/shell/`, `src/components/toolbar/`, `src/components/inspector/`, `src/stores/`
- **Chí Trọng**: `src-tauri/src/crdt/`, `src-tauri/src/p2p/`
