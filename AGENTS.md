# AGENTS.md

## Project & MVP scope

- **FSD**: Local-first & P2P collaborative wireframe desktop app (**Tauri**: **Vue** frontend + **Rust** backend, Apache 2.0).
- **MVP v1 in-scope**:
  - Components: `frame`, `rect`, `text`, `button`, `input`, `image`, `navbar`, and real shapes `ellipse`, `triangle`, `diamond`, `hexagon`, `star`, `note`.
  - Local-first storage (offline-capable, crash-safe), `.fsd` ZIP export/import (`manifest.json` with `schemaVersion`, `document.json` with optional `tabs` / `activeTabId`, `assets/`).
  - **Team Space** (opens a `.fsd` archive and surfaces its internal `tab_file` entries; note: current repo doc/spec also mentions shared multi-`.fsd` folders, so align `GLOSSARY.md`/ADR before P2P sync rollout) + P2P Room/Mesh (`iroh`) + CRDT sync (`loro` with Shallow Snapshot and a GitHub-style Diff View for conflicts), `joinCode` auth/discovery, folder-level `Can view` / `Can edit` roles (default `Can edit` for local opens; RBAC enforced on Team Space entry), cursor `< 100ms` / data `< 1s` / LAN `< 50ms`.
  - Vietnamese IME (`Telex` / `VNI`), Hybrid Undo/Redo + Snapshot history, PDF export, Dark Mode, Tauri Updater (`minisign`).
  - **MCP Server (v1)**: Expose local `.fsd` / `BoardDocument` read tools and RBAC-guarded write tools (`Can edit` required; mutations routed through `BoardCommand` / `loro` CRDT and snapshot history).
- **Out of scope for v1**: `select`, `checkbox`, `sidebar`, `table`, `line`, MCP client (external tool calls inside app), mobile, Linux/macOS Intel, paid code signing. Target platforms: Windows & macOS Apple Silicon.

## Engineering & code quality

Apply pragmatic senior-engineer standards to every change:

1. **Scope first**: inspect relevant callers, types, tests, and configs before editing; fix shared root causes rather than patching symptoms.
2. **Simplest complete solution (YAGNI)**: omit unrequested features; reuse existing helpers, standard library, and installed dependencies before adding abstractions or new packages.
3. **Explicit clean code**: use precise names, single-purpose functions, shallow control flow with early returns, explicit error paths, and named constants instead of magic values; comment only non-obvious _why_.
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

### Architecture & Tech Stack

- **Frontend**: `Vue 3 + Konva (vue-konva)`, `shadcn-vue`, `Tailwind CSS`, `BackendAdapter` (`TauriAdapter` / `MockAdapter`), `tauri-specta` type-safe IPC bindings.
- **Backend & Sync**: Rust (`Tauri v2`), `loro` (`LoroMap` + `LoroMovableList` + `Shallow Snapshot`), `iroh` (P2P QUIC + Dynamic Introducer), atomic file-based storage, `Export PDF` (selected, specific wireframes, or all).
- **Internal team specs**: Indexed in `docs/agents/issue-tracker.md`.
