# FSD

A local-first & P2P collaborative wireframe desktop application built with Tauri, Vue 3, Konva, Rust, and `loro` CRDT.

## Language

**ShapeNode**:
A single flat wireframe node rendered on the canvas, identified by a unique ID and typed by one of the seven v1 kinds (`frame`, `rect`, `text`, `button`, `input`, `image`, `navbar`).
_Avoid_: Element, widget, component, canvas item

**BoardMeta**:
The lightweight metadata of a board (`id`, `title`, `schemaVersion`, `appVersion`, `createdAt`, `updatedAt`), stored in `manifest.json` so the Home screen can list boards without parsing full documents.
_Avoid_: Manifest header, board info, file header

**BoardDocument**:
The persistent canvas state stored in `document.json`, containing flat **ShapeNode** entries and saved **DocumentSnapshot** history without duplicating **BoardMeta**.
_Avoid_: Document data, canvas file

**BoardSnapshot**:
The runtime IPC payload sent from Rust to Vue when opening a board, combining **BoardMeta**, **ShapeNode** list, and **DocumentSnapshot** list.
_Avoid_: Full state, board dump

**DocumentSnapshot**:
A point-in-time saved state entry inside **BoardDocument** used for version history and recovery.
_Avoid_: Save point, checkpoint

**BoardCommand**:
A discrete, durable state mutation sent from Vue to the Rust command dispatcher (`CreateShape`, `CommitTransform`, `UpdateProps`, `DeleteShapes`, `ReorderLayer`, `Group`, `Ungroup`).
_Avoid_: Action, event, mutation

**BoardDelta**:
The incremental state change (`added`, `updated`, `removedIds`) emitted from Rust to Vue during runtime sync from peers or external tools.
_Avoid_: Patch, diff

**EphemeralPayload**:
Transient peer presence state (`peerId`, `peerName`, `cursor`, `selectedIds`, `draggingGhost`) broadcast at runtime without being persisted to **BoardDocument**.
_Avoid_: Presence state, cursor event

**DraggingGhost**:
A lightweight transform preview (`id`, `x`, `y`, optional `width`, `height`, `rotation`) inside **EphemeralPayload** used to render peer drag previews over P2P before `CommitTransform` is committed.
_Avoid_: Ghost shape, preview node

**TeamSpace**:
The shared P2P workspace section on the Home screen (`space: "team"`) holding shared `.fsd` **Board** rooms. Each shared **Board** maps to its own P2P room (`joinCode`, `topic_hex`, and `LoroDoc`) with room-level `Can edit` / `Can view` / `Kicked` permissions enforced across the **Board** and all of its internal sheet tabs (`TabFile` entries in `document.json`).
_Avoid_: Workspace room, shared drive

**Board**:
A single `.fsd` wireframe file composed of one **BoardMeta** and one **BoardDocument**.
_Avoid_: Page, canvas file, project file

**Solo**:
The local-only section on the Home screen holding individual **Board** files stored outside any **TeamSpace**.
_Avoid_: Personal workspace, private room

**McpServer**:
The local MCP (Model Context Protocol) server exposed by FSD so external AI clients can inspect **BoardMeta** / **ShapeNode** state and submit RBAC-guarded **BoardCommand** writes through `loro` CRDT.
_Avoid_: AI plugin, MCP client
