# ADR-0003: Local MCP Server with RBAC and CRDT Guardrails

- **Status**: Accepted
- **Date**: 2026-12-26
- **Scope**: MVP v1 (moved from out-of-scope to in-scope for MCP Server only)

## Context

Users want external AI clients (such as Claude Desktop or Cursor) to inspect FSD boards and create/update wireframes without bypassing local-first persistence, P2P `loro` CRDT invariants, or folder-level permissions.

## Decision

Expose a local **MCP Server** (stdio/local transport) scoped to the active workspace/board:

1. **Read-only tools**: list boards, read `BoardMeta`, inspect `ShapeNode` trees and snapshots.
2. **Write tools**: require `Can edit` role (block `Can view` and unauthenticated/out-of-scope writes) and route mutations through `BoardCommand` so `loro` CRDT, undo/redo, and snapshot history remain consistent.
3. **MCP Client deferred**: calling external MCP servers from inside the FSD UI remains out of scope for v1.

## Consequences

- Reuses `crates/fsd-contract/` and `packages/contract/` as the single source of truth.
- Prevents silent P2P divergence or permission bypasses by AI agents.
- Adds local transport/auth scoping and integration test requirements.
