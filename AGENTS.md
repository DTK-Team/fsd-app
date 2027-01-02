# AGENTS.md

## Project & MVP scope

- **FSD**: Local-first & P2P collaborative wireframe desktop app (**Tauri v2**: **Vue 3** frontend + **Rust** backend, Apache 2.0).
- **MVP v1 in-scope**:
  - **`ShapeKind` values** in the data contract: 7 primitives (`frame`, `rect`, `text`, `button`, `input`, `image`, `navbar`) and real shapes (`ellipse`, `triangle`, `diamond`, `hexagon`, `star`, `note`). Composite wireframe blocks (`src/lib/canvas/blocks/`), ERD entities (`src/lib/canvas/entity.ts`) and connectors (`src/lib/canvas/connector.ts`) are built on top of these kinds; do not add further `ShapeKind` variants without team agreement.
  - **Local-first storage & export**: offline-capable, crash-safe atomic persistence (with WAL/backup recovery), `.fsd` ZIP export/import (`manifest.json` with `schemaVersion`, `document.json` with optional `tabs` / `activeTabId`, `assets/`), PNG export (single/batch frames, selected or all), and PDF export (v1 scope).
  - **Team Space & P2P sync**: shared `.fsd` **Board** rooms in the Home screen's `Team Space` section (`space: "team"`). Each shared **Board** maps to its own `iroh` P2P room/mesh (`topic_hex`, `joinCode`, `LoroDoc`) with `loro` CRDT sync (Shallow Snapshot + GitHub-style merge conflict Diff View) and room-level `Can edit` / `Can view` / `Kicked` RBAC enforced across the board and all of its internal sheet tabs (`TabFile` entries; local Solo opens default to `Can edit`). Latency targets: cursor `< 100ms` / data `< 1s` / LAN `< 50ms`.
  - **UX & updates**: Vietnamese IME (`Telex` / `VNI`), bilingual i18n (`vi`/`en`), Hybrid Undo/Redo + Snapshot history, Dark Mode, Tauri Updater (`minisign`).
  - **Local MCP Server (v1)**: `fsd-mcp` binary over `stdio` transport plus local app bridge (`src-tauri/src/mcp.rs`, `src-tauri/src/mcp_bridge.rs`) exposing board/node read tools and RBAC-guarded write tools (`Can edit` required; mutations routed through `BoardCommand` / `loro` CRDT and snapshot history).
- **Out of scope for v1**: extra contract `ShapeKind` variants (`select`, `checkbox`, `sidebar`, `table`, `line`), MCP client (calling external MCP servers inside the app), mobile, Linux/macOS Intel, paid code signing.
- **Target platforms**: Windows (`x86_64-pc-windows-msvc`) & macOS Apple Silicon (`aarch64-apple-darwin`; `.github/workflows/release.yml` cross-compiles Apple Silicon on `macos-15-intel`).

## Mandatory Cross-Cutting Checklist (before finishing any change)

Verify every applicable item before marking work done:

1. **RBAC on every write path**: reject `Can view`, `Kicked`, and `RoomClosed` states at both UI (`useEditGuard` / role checks) and Rust backend (`P2pRoomState::ensure_can_edit` / `ensure_can_edit_sync`), including `add_board_asset`, snapshots, `rename_board`, and MCP writes.
2. **Peer hold lock (`heldBy` / `isHeld`)**: check target node lock and peer-hold state directly by target node ID (not just current selection) before mutating, grouping, locking, renaming, or deleting.
3. **Viewport culling safety**: any feature needing all nodes (PNG export, marquee selection, bounds calculation) must operate on data-model nodes or disable culling (`exportingCanvas`), never rely solely on currently rendered Konva nodes.
4. **UTF-8 safe Rust string handling**: never byte-slice `&str` with arithmetic offsets like `s[s.len() - 4..]` (panics on Vietnamese diacritics); use `.as_bytes()`, `strip_suffix`, or char-boundary-safe APIs.
5. **i18n parity (Native + Web)**: every new or edited user-facing menu or UI label must be localized (`vi`/`en`) consistently across `src/composables/useLocale.ts`, `src/components/layout/WebMenuBar.vue`, and native Rust menus in `src-tauri/src/lib.rs`.
6. **PR size & verification**: keep changes small and single-ticket scoped; run `npm run lint`, `npm run format:check`, `npm test`, `npm run build`, and for each touched Rust crate (`src-tauri`, `crates/fsd-core`, `crates/fsd-contract`) run `cargo clippy --manifest-path <crate>/Cargo.toml --all-targets -- -D warnings` and `cargo test --manifest-path <crate>/Cargo.toml`. Report any unverified checks explicitly.

## Engineering & code quality

Follow `CODING_STANDARDS.md` and apply pragmatic senior-engineer standards to every change:

1. **Scope first**: inspect relevant callers, types, tests, and configs before editing; fix shared root causes rather than patching symptoms.
2. **Simplest complete solution (YAGNI)**: omit unrequested features; reuse existing helpers, standard library, and installed dependencies before adding abstractions or new packages.
3. **Explicit clean code**: use precise names, single-purpose functions, shallow control flow with early returns, explicit error paths, and named constants instead of magic values; comment only non-obvious *why*.
4. **Rust & data integrity**: return typed `Result` errors and keep Tauri IPC commands thin; guard local-first persistence, `.fsd` ZIP/`schemaVersion` compatibility, CRDT merge invariants, and RBAC write-blocking against crashes and race conditions.
5. **Vue & canvas UX**: keep components focused on UI and extract canvas/state logic into composables or stores; preserve Vietnamese IME (`Telex`/`VNI`) composition events and smooth rendering at `>= 200` elements.
6. **Focused tests**: add targeted tests for non-trivial logic (CRDT conflict/merge, `.fsd` round-trip, permissions/RBAC, peer holds, crash safety) alongside the verification suite above.

## Agent skills

### Issue tracker

Issues live in Linear under team `FSD app` (`DRA`), project `FSD MVP (v1)`, managed via the `linear_linear` MCP tools. See `docs/agents/issue-tracker.md`.

### Triage labels

Canonical 5-role triage vocabulary (`needs-triage`, `needs-info`, `ready-for-agent`, `ready-for-human`, `wontfix`). See `docs/agents/triage-labels.md`.

### Domain docs

Single-context layout (`GLOSSARY.md` and `docs/adr/` at the repo root). See `docs/agents/domain.md`.

### Data Contract (Single Source of Truth)

Shared `.fsd` schemas and IPC contracts live in `schemas/` (`manifest.schema.json`, `document.schema.json`), `crates/fsd-contract/` (Rust `serde`), and `packages/contract/` (`@fsd/contract` TypeScript types). Frontend and backend must import from these contracts instead of redefining duplicate types.

### Architecture & Tech Stack

- **Frontend**: `Vue 3 + TypeScript`, `Konva (vue-konva)`, `Tailwind CSS v4`, `lucide-vue-next`, `vue-sonner`, and `BackendAdapter` (`TauriAdapter` / `MockAdapter`) exchanging typed `@fsd/contract` payloads over Tauri `invoke()`/`emit()`.
- **Backend & Sync**: Rust (`Tauri v2`), `crates/fsd-core` with `loro` (`LoroMap` + `LoroMovableList` + `Shallow Snapshot`) and `iroh` (`iroh`, `iroh-gossip`, `iroh-blobs` P2P QUIC + Dynamic Introducer), atomic crash-safe file storage, PNG/ZIP export, local MCP `stdio` server (`fsd-mcp`) + bridge (`src-tauri/src/mcp_bridge.rs`).
- **Internal team specs**: Indexed in `docs/agents/issue-tracker.md`.
