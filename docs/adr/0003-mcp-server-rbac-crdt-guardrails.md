# ADR-0003: Local MCP Server with RBAC and CRDT Guardrails

- **Status**: Accepted
- **Date**: 2026-12-26
- **Scope**: MVP v1 (moved from out-of-scope to in-scope for MCP Server only)

## Context

Users want external AI clients (such as Claude Desktop or Cursor) to inspect FSD boards and create/update wireframes without bypassing local-first persistence, P2P `loro` CRDT invariants, or folder-level permissions.

## Decision

Expose a local **MCP Server** over **`stdio` transport only** for v1 (no HTTP/SSE listening port in v1; if a local HTTP transport is ever introduced in v2, it must bind strictly to `127.0.0.1` with a random per-session bearer token and `Origin` check), scoped to the active workspace/board:

1. **Read-only tools**: list boards, read `BoardMeta`, inspect `ShapeNode` trees and snapshots.
2. **Write tools**: enforce the shared backend `Can edit` RBAC guard (`P2pRoomState::ensure_can_edit`, rejecting `Can view` and out-of-scope writes before mutating local state) and route all mutations through `BoardCommand` so `loro` CRDT, undo/redo, and snapshot history remain consistent.
3. **MCP Client deferred**: calling external MCP servers from inside the FSD UI remains out of scope for v1.

## Consequences

- Reuses `crates/fsd-contract/` and `packages/contract/` as the single source of truth.
- Prevents silent P2P divergence or `local_role` permission bypasses by AI agents.
- Requires integration tests verifying that `Can view` peers and MCP write tools targeting a `Can view` board are rejected without mutating `AppState`, disk, or `LoroDoc`.
