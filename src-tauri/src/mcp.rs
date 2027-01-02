use fsd_contract::{
    validate_shape_node, BoardAccessRole, BoardCommand, BoardDelta, BoardMeta, BoardSnapshot,
    ShapeNode, ShapePropsPatch, ShapeStylePatch,
};
use serde_json::{json, Value};
use tauri::Emitter;
use tokio::io::{AsyncBufRead, AsyncBufReadExt, AsyncWrite, AsyncWriteExt};

use crate::commands::fsd::{persist_args_now, validate_board_id, AppState, SnapshotSummary};
use crate::commands::p2p::{
    broadcast_ai_cursor, broadcast_board_delta_and_ack, broadcast_snapshot_changes,
    sanitize_ai_cursor_name, P2pRoomState,
};

pub const MCP_PROTOCOL_VERSION: &str = "2024-11-05";
pub const AI_CURSOR_PEER_ID: &str = "mcp-ai";
const JSONRPC_VERSION: &str = "2.0";
const ERR_PARSE: i32 = -32700;
const ERR_INVALID_REQUEST: i32 = -32600;
const ERR_METHOD_NOT_FOUND: i32 = -32601;
const ERR_INVALID_PARAMS: i32 = -32602;

/// Local MCP server over `stdio` transport only (ADR-0003).
///
/// Reuses `fsd-contract` types/validation, enforces `P2pRoomState::ensure_can_edit`
/// before every write, and routes mutations through `BoardCommand` / Loro CRDT.
#[derive(Clone)]
pub struct McpServer {
    app_state: AppState,
    room_state: P2pRoomState,
    scoped_board_id: Option<String>,
    app_handle: Option<tauri::AppHandle>,
}

impl McpServer {
    pub fn new(
        app_state: AppState,
        room_state: P2pRoomState,
        scoped_board_id: Option<String>,
    ) -> Result<Self, String> {
        let scoped_board_id = match scoped_board_id {
            Some(id) => {
                validate_board_id(&id)?;
                Some(id)
            }
            None => None,
        };
        Ok(Self {
            app_state,
            room_state,
            scoped_board_id,
            app_handle: None,
        })
    }

    /// Attaches the live Tauri `AppHandle` so writes emit live canvas deltas,
    /// broadcast to P2P rooms, and show the AI cursor locally and on teammates' screens.
    pub fn with_app_handle(mut self, app_handle: tauri::AppHandle) -> Self {
        self.app_handle = Some(app_handle);
        self
    }

    /// Runs the newline-delimited JSON-RPC 2.0 MCP loop over stdin/stdout.
    pub async fn run_stdio(&self) -> std::io::Result<()> {
        let stdin = tokio::io::BufReader::new(tokio::io::stdin());
        let stdout = tokio::io::stdout();
        self.serve_stream(stdin, stdout).await
    }

    /// Processes newline-delimited JSON-RPC 2.0 messages on any async reader/writer pair.
    pub async fn serve_stream<R, W>(&self, mut reader: R, mut writer: W) -> std::io::Result<()>
    where
        R: AsyncBufRead + Unpin,
        W: AsyncWrite + Unpin,
    {
        let mut line = String::new();
        loop {
            line.clear();
            let read = reader.read_line(&mut line).await?;
            if read == 0 {
                break;
            }
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            if let Some(response) = self.handle_message(trimmed).await {
                let encoded = serde_json::to_string(&response)
                    .map_err(|err| std::io::Error::new(std::io::ErrorKind::InvalidData, err))?;
                writer.write_all(encoded.as_bytes()).await?;
                writer.write_all(b"\n").await?;
                writer.flush().await?;
            }
        }
        Ok(())
    }

    /// Handles a single JSON-RPC 2.0 request or notification line.
    pub async fn handle_message(&self, raw: &str) -> Option<Value> {
        let msg: Value = match serde_json::from_str(raw) {
            Ok(v) => v,
            Err(err) => {
                return Some(jsonrpc_error(
                    Value::Null,
                    ERR_PARSE,
                    format!("Parse error: {err}"),
                ));
            }
        };

        let Some(obj) = msg.as_object() else {
            return Some(jsonrpc_error(
                Value::Null,
                ERR_INVALID_REQUEST,
                "Request must be a JSON object",
            ));
        };

        let id = obj.get("id").cloned();
        let Some(method) = obj.get("method").and_then(Value::as_str) else {
            return id.map(|req_id| {
                jsonrpc_error(req_id, ERR_INVALID_REQUEST, "Missing string 'method' field")
            });
        };

        // Notifications have no `id` and expect no response.
        let req_id = id?;

        let params = obj.get("params").cloned().unwrap_or_else(|| json!({}));
        match method {
            "initialize" => {
                let protocol_version = params
                    .get("protocolVersion")
                    .and_then(Value::as_str)
                    .unwrap_or(MCP_PROTOCOL_VERSION);
                let result = json!({
                    "protocolVersion": protocol_version,
                    "capabilities": {
                        "tools": {}
                    },
                    "serverInfo": {
                        "name": "fsd-mcp",
                        "version": env!("CARGO_PKG_VERSION")
                    }
                });
                Some(jsonrpc_result(req_id, result))
            }
            "ping" => Some(jsonrpc_result(req_id, json!({}))),
            "tools/list" => Some(jsonrpc_result(req_id, json!({ "tools": tool_definitions() }))),
            "tools/call" => {
                let Some(tool_name) = params.get("name").and_then(Value::as_str) else {
                    return Some(jsonrpc_error(
                        req_id,
                        ERR_INVALID_PARAMS,
                        "Missing string 'params.name'",
                    ));
                };
                let args = params
                    .get("arguments")
                    .cloned()
                    .unwrap_or_else(|| json!({}));
                let response = match self.call_tool(tool_name, args).await {
                    Ok(payload) => tool_success(payload),
                    Err(err) => tool_error(err),
                };
                Some(jsonrpc_result(req_id, response))
            }
            _ => Some(jsonrpc_error(
                req_id,
                ERR_METHOD_NOT_FOUND,
                format!("Method not found: {method}"),
            )),
        }
    }

    /// Executes an MCP tool directly (used by `tools/call` and tests).
    pub async fn call_tool(&self, name: &str, args: Value) -> Result<Value, String> {
        match name {
            "list_boards" => self.tool_list_boards(),
            "get_board" => self.tool_get_board(args).await,
            "list_shapes" => self.tool_list_shapes(args).await,
            "list_snapshots" => self.tool_list_snapshots(args).await,
            "get_undo_redo_state" => self.tool_get_undo_redo_state(args).await,
            "dispatch_command" => self.tool_dispatch_command(args).await,
            "create_shape" => self.tool_create_shape(args).await,
            "update_shape" => self.tool_update_shape(args).await,
            "delete_shapes" => self.tool_delete_shapes(args).await,
            "create_snapshot" => self.tool_create_snapshot(args).await,
            "restore_snapshot" => self.tool_restore_snapshot(args).await,
            "undo_board" => self.tool_undo_or_redo(args, false).await,
            "redo_board" => self.tool_undo_or_redo(args, true).await,
            "move_cursor" => self.tool_move_cursor(args).await,
            _ => Err(format!("Unknown MCP tool: {name}")),
        }
    }

    fn ensure_in_scope(&self, board_id: &str) -> Result<(), String> {
        validate_board_id(board_id)?;
        if let Some(scoped) = &self.scoped_board_id {
            if board_id != scoped {
                return Err(format!(
                    "Board '{board_id}' nằm ngoài phạm vi MCP server (scoped to '{scoped}')."
                ));
            }
        }
        Ok(())
    }

    async fn ensure_board_exists(&self, board_id: &str) -> Result<(), String> {
        let in_memory = self.app_state.boards.read().await.contains_key(board_id);
        if in_memory || self.app_state.board_exists(board_id).await {
            return Ok(());
        }
        Err(format!("Không tìm thấy board '{board_id}'."))
    }

    async fn ensure_writable_board(&self, board_id: &str) -> Result<(), String> {
        self.ensure_in_scope(board_id)?;
        // Enforce RBAC before touching AppState, disk, or LoroDoc (ADR-0003).
        self.room_state.ensure_can_edit(board_id).await?;
        self.ensure_board_exists(board_id).await?;
        Ok(())
    }

    fn tool_list_boards(&self) -> Result<Value, String> {
        let mut boards: Vec<BoardMeta> = self.app_state.list_boards_sync()?;
        if let Some(scoped) = &self.scoped_board_id {
            boards.retain(|meta| meta.id == *scoped);
        }
        serde_json::to_value(json!({ "boards": boards })).map_err(|err| err.to_string())
    }

    async fn tool_get_board(&self, args: Value) -> Result<Value, String> {
        let board_id = required_string(&args, "boardId")?;
        self.ensure_in_scope(&board_id)?;
        self.ensure_board_exists(&board_id).await?;
        let snapshot: BoardSnapshot = self.app_state.open_board_async(&board_id).await?;
        let role: BoardAccessRole = self.room_state.board_role(&board_id).await;
        Ok(json!({
            "role": role,
            "snapshot": snapshot,
        }))
    }

    async fn tool_list_shapes(&self, args: Value) -> Result<Value, String> {
        let board_id = required_string(&args, "boardId")?;
        self.ensure_in_scope(&board_id)?;
        self.ensure_board_exists(&board_id).await?;
        let kind_filter = args.get("kind").and_then(Value::as_str);
        let group_filter = args.get("groupId").and_then(Value::as_str);
        let snapshot = self.app_state.open_board_async(&board_id).await?;
        let nodes: Vec<ShapeNode> = snapshot
            .nodes
            .into_iter()
            .filter(|node| match kind_filter {
                Some(kind) => node_kind_str(node) == kind,
                None => true,
            })
            .filter(|node| match group_filter {
                Some(group_id) => node.group_id.as_deref() == Some(group_id),
                None => true,
            })
            .collect();
        Ok(json!({
            "boardId": board_id,
            "count": nodes.len(),
            "nodes": nodes,
        }))
    }

    async fn tool_list_snapshots(&self, args: Value) -> Result<Value, String> {
        let board_id = required_string(&args, "boardId")?;
        self.ensure_in_scope(&board_id)?;
        self.ensure_board_exists(&board_id).await?;
        let snapshots: Vec<SnapshotSummary> =
            self.app_state.list_snapshots_async(&board_id).await?;
        Ok(json!({
            "boardId": board_id,
            "snapshots": snapshots,
        }))
    }

    async fn tool_get_undo_redo_state(&self, args: Value) -> Result<Value, String> {
        let board_id = required_string(&args, "boardId")?;
        self.ensure_in_scope(&board_id)?;
        self.ensure_board_exists(&board_id).await?;
        let state = self.app_state.get_undo_redo_state_async(&board_id).await?;
        serde_json::to_value(state).map_err(|err| err.to_string())
    }

    async fn emit_and_broadcast_ai_cursor(
        &self,
        board_id: &str,
        x: f64,
        y: f64,
        sheet_id: Option<String>,
        peer_name: Option<String>,
    ) {
        let label = sanitize_ai_cursor_name(peer_name.as_deref());
        let clean_sheet = sheet_id
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        if let Some(app) = &self.app_handle {
            let payload = json!({
                "peerId": AI_CURSOR_PEER_ID,
                "peerName": label,
                "cursor": { "x": x, "y": y },
                "selectedIds": [],
                "draggingGhost": null,
                "sheetId": clean_sheet,
            });
            let _ = app.emit(&format!("fsd://board/{board_id}/ephemeral"), &payload);
        }
        broadcast_ai_cursor(
            self.room_state.clone(),
            board_id,
            x,
            y,
            clean_sheet,
            Some(label),
        )
        .await;
    }

    async fn publish_live_delta(&self, board_id: &str, delta: &BoardDelta) {
        let has_changes =
            !delta.added.is_empty() || !delta.updated.is_empty() || !delta.removed_ids.is_empty();
        if !has_changes {
            return;
        }
        if let Some(app) = &self.app_handle {
            let _ = app.emit(&format!("fsd://board/{board_id}/delta"), delta);
            self.app_state
                .schedule_sync_linked_fsd(board_id.to_string(), Some(app.clone()));
        }
        broadcast_board_delta_and_ack(
            self.room_state.clone(),
            Some(self.app_state.clone()),
            board_id.to_string(),
            delta.clone(),
        )
        .await;
    }

    async fn apply_board_command(
        &self,
        board_id: &str,
        command: BoardCommand,
        sheet_id: Option<String>,
        peer_name: Option<String>,
    ) -> Result<Value, String> {
        self.ensure_writable_board(board_id).await?;
        validate_board_command(&command)?;

        let pre_cursor = match &command {
            BoardCommand::CreateShape { node } => Some(node_center(node)),
            BoardCommand::CreateShapes { nodes } => nodes.first().map(node_center),
            BoardCommand::CommitTransform { transforms } => transforms
                .first()
                .map(|t| (t.x + t.width / 2.0, t.y + t.height / 2.0)),
            BoardCommand::DeleteShapes { ids } => self
                .app_state
                .open_board_async(board_id)
                .await
                .ok()
                .and_then(|snap| first_matching_center(&snap.nodes, ids)),
            _ => None,
        };
        if let Some((x, y)) = pre_cursor {
            self.emit_and_broadcast_ai_cursor(
                board_id,
                x,
                y,
                sheet_id.clone(),
                peer_name.clone(),
            )
            .await;
        }

        let post_cursor_hint = command_post_cursor_hint(&command);
        let (snapshot, delta, persist_args) = self
            .app_state
            .dispatch_command_with_delta_async(board_id, command)
            .await?;
        if let Some((board_dir, meta, document, doc)) = persist_args {
            persist_args_now(board_dir, meta, document, doc).await?;
        }

        if pre_cursor.is_none() {
            if let Some((x, y)) =
                resolve_post_cursor(&snapshot.nodes, &delta, post_cursor_hint.as_ref())
            {
                self.emit_and_broadcast_ai_cursor(board_id, x, y, sheet_id, peer_name)
                    .await;
            }
        }
        self.publish_live_delta(board_id, &delta).await;

        let undo_redo = self.app_state.get_undo_redo_state_async(board_id).await?;
        Ok(json!({
            "snapshot": snapshot,
            "delta": delta,
            "undoRedo": undo_redo,
        }))
    }

    async fn tool_dispatch_command(&self, args: Value) -> Result<Value, String> {
        let board_id = required_string(&args, "boardId")?;
        let command_value = args
            .get("command")
            .cloned()
            .ok_or_else(|| "Missing required field 'command'".to_string())?;
        let command: BoardCommand = serde_json::from_value(command_value)
            .map_err(|err| format!("Invalid BoardCommand: {err}"))?;
        let (sheet_id, peer_name) = optional_cursor_meta(&args);
        self.apply_board_command(&board_id, command, sheet_id, peer_name)
            .await
    }

    async fn tool_create_shape(&self, args: Value) -> Result<Value, String> {
        let board_id = required_string(&args, "boardId")?;
        let node_value = args
            .get("node")
            .cloned()
            .ok_or_else(|| "Missing required field 'node'".to_string())?;
        let node: ShapeNode = serde_json::from_value(node_value)
            .map_err(|err| format!("Invalid ShapeNode: {err}"))?;
        let (sheet_id, peer_name) = optional_cursor_meta(&args);
        self.apply_board_command(
            &board_id,
            BoardCommand::CreateShape { node },
            sheet_id,
            peer_name,
        )
        .await
    }

    async fn tool_update_shape(&self, args: Value) -> Result<Value, String> {
        let board_id = required_string(&args, "boardId")?;
        let id = required_string(&args, "id")?;
        let patch_value = args
            .get("patch")
            .cloned()
            .ok_or_else(|| "Missing required field 'patch'".to_string())?;
        let patch: ShapePropsPatch = serde_json::from_value(patch_value)
            .map_err(|err| format!("Invalid ShapePropsPatch: {err}"))?;
        let (sheet_id, peer_name) = optional_cursor_meta(&args);
        self.apply_board_command(
            &board_id,
            BoardCommand::UpdateProps { id, patch },
            sheet_id,
            peer_name,
        )
        .await
    }

    async fn tool_delete_shapes(&self, args: Value) -> Result<Value, String> {
        let board_id = required_string(&args, "boardId")?;
        let ids_value = args
            .get("ids")
            .cloned()
            .ok_or_else(|| "Missing required field 'ids'".to_string())?;
        let ids: Vec<String> = serde_json::from_value(ids_value)
            .map_err(|err| format!("Invalid 'ids' array: {err}"))?;
        let (sheet_id, peer_name) = optional_cursor_meta(&args);
        self.apply_board_command(
            &board_id,
            BoardCommand::DeleteShapes { ids },
            sheet_id,
            peer_name,
        )
        .await
    }

    async fn tool_create_snapshot(&self, args: Value) -> Result<Value, String> {
        let board_id = required_string(&args, "boardId")?;
        self.ensure_writable_board(&board_id).await?;
        let label = args
            .get("label")
            .and_then(Value::as_str)
            .map(ToOwned::to_owned);
        let (summary, room_record, pruned_ids, persist_args) = self
            .app_state
            .create_snapshot_async(&board_id, label, false)
            .await?;
        if let Some((board_dir, meta, document, doc)) = persist_args {
            persist_args_now(board_dir, meta, document, doc).await?;
            if let Some(app) = &self.app_handle {
                self.app_state
                    .schedule_sync_linked_fsd(board_id.clone(), Some(app.clone()));
            }
        }
        let upserted: Vec<_> = room_record.into_iter().collect();
        if !upserted.is_empty() || !pruned_ids.is_empty() {
            let committed = broadcast_snapshot_changes(
                self.room_state.clone(),
                board_id.clone(),
                upserted,
                pruned_ids,
            )
            .await;
            if !committed {
                self.app_state.mark_board_dirty_offline(&board_id, true).await;
            }
        }
        Ok(json!({ "snapshot": summary }))
    }

    async fn tool_restore_snapshot(&self, args: Value) -> Result<Value, String> {
        let board_id = required_string(&args, "boardId")?;
        self.ensure_writable_board(&board_id).await?;
        let snapshot_id = required_string(&args, "snapshotId")?;
        let (sheet_id, peer_name) = optional_cursor_meta(&args);
        let (snapshot, delta, backup_room_record, persist_args) = self
            .app_state
            .restore_snapshot_async(&board_id, &snapshot_id)
            .await?;
        if let Some((board_dir, meta, document, doc)) = persist_args {
            persist_args_now(board_dir, meta, document, doc).await?;
            let backup_committed = if let Some(backup) = backup_room_record {
                broadcast_snapshot_changes(
                    self.room_state.clone(),
                    board_id.clone(),
                    vec![backup],
                    Vec::new(),
                )
                .await
            } else {
                true
            };
            if !backup_committed {
                self.app_state.mark_board_dirty_offline(&board_id, true).await;
            }
            if let Some((x, y)) = delta_cursor_center(&delta) {
                self.emit_and_broadcast_ai_cursor(&board_id, x, y, sheet_id, peer_name)
                    .await;
            }
            if let Some(app) = &self.app_handle {
                let _ = app.emit(&format!("fsd://board/{board_id}/delta"), &delta);
                self.app_state
                    .schedule_sync_linked_fsd(board_id.clone(), Some(app.clone()));
            }
            if backup_committed {
                broadcast_board_delta_and_ack(
                    self.room_state.clone(),
                    Some(self.app_state.clone()),
                    board_id,
                    delta.clone(),
                )
                .await;
            }
        }
        Ok(json!({
            "snapshot": snapshot,
            "delta": delta,
        }))
    }

    async fn tool_undo_or_redo(&self, args: Value, is_redo: bool) -> Result<Value, String> {
        let board_id = required_string(&args, "boardId")?;
        self.ensure_writable_board(&board_id).await?;
        let (sheet_id, peer_name) = optional_cursor_meta(&args);
        let (result, delta, persist_args): (_, BoardDelta, _) = if is_redo {
            self.app_state.redo_board_async(&board_id).await?
        } else {
            self.app_state.undo_board_async(&board_id).await?
        };
        if let Some((board_dir, meta, document, doc)) = persist_args {
            persist_args_now(board_dir, meta, document, doc).await?;
            if let Some((x, y)) = delta_cursor_center(&delta) {
                self.emit_and_broadcast_ai_cursor(&board_id, x, y, sheet_id, peer_name)
                    .await;
            }
            self.publish_live_delta(&board_id, &delta).await;
        }
        Ok(json!({
            "result": result,
            "delta": delta,
        }))
    }

    async fn tool_move_cursor(&self, args: Value) -> Result<Value, String> {
        let board_id = required_string(&args, "boardId")?;
        self.ensure_writable_board(&board_id).await?;
        let x = required_finite_f64(&args, "x")?;
        let y = required_finite_f64(&args, "y")?;
        let (sheet_id, peer_name) = optional_cursor_meta(&args);
        let label = sanitize_ai_cursor_name(peer_name.as_deref());
        self.emit_and_broadcast_ai_cursor(&board_id, x, y, sheet_id.clone(), Some(label.clone()))
            .await;
        Ok(json!({
            "boardId": board_id,
            "peerId": AI_CURSOR_PEER_ID,
            "peerName": label,
            "x": x,
            "y": y,
            "sheetId": sheet_id,
            "liveEmitted": self.app_handle.is_some(),
        }))
    }
}

enum PostCursorHint {
    Ids(Vec<String>),
    Group(String),
}

fn command_post_cursor_hint(command: &BoardCommand) -> Option<PostCursorHint> {
    match command {
        BoardCommand::UpdateProps { id, .. } | BoardCommand::ReorderLayer { id, .. } => {
            Some(PostCursorHint::Ids(vec![id.clone()]))
        }
        BoardCommand::Group { ids, .. } => Some(PostCursorHint::Ids(ids.clone())),
        BoardCommand::Ungroup { group_id } => Some(PostCursorHint::Group(group_id.clone())),
        _ => None,
    }
}

fn node_center(node: &ShapeNode) -> (f64, f64) {
    (node.x + node.width / 2.0, node.y + node.height / 2.0)
}

fn first_matching_center(nodes: &[ShapeNode], ids: &[String]) -> Option<(f64, f64)> {
    nodes
        .iter()
        .find(|n| ids.iter().any(|id| id == &n.id))
        .map(node_center)
}

fn average_center(points: &[(f64, f64)]) -> Option<(f64, f64)> {
    if points.is_empty() {
        return None;
    }
    let (sx, sy) = points
        .iter()
        .fold((0.0, 0.0), |(ax, ay), (x, y)| (ax + x, ay + y));
    let count = points.len() as f64;
    Some((sx / count, sy / count))
}

fn delta_cursor_center(delta: &BoardDelta) -> Option<(f64, f64)> {
    delta
        .added
        .first()
        .or_else(|| delta.updated.first())
        .map(node_center)
}

fn resolve_post_cursor(
    nodes: &[ShapeNode],
    delta: &BoardDelta,
    hint: Option<&PostCursorHint>,
) -> Option<(f64, f64)> {
    if let Some(hint) = hint {
        match hint {
            PostCursorHint::Ids(ids) => {
                let pts: Vec<(f64, f64)> = nodes
                    .iter()
                    .filter(|n| ids.iter().any(|id| id == &n.id))
                    .map(node_center)
                    .collect();
                if let Some(center) = average_center(&pts) {
                    return Some(center);
                }
            }
            PostCursorHint::Group(group_id) => {
                let pts: Vec<(f64, f64)> = nodes
                    .iter()
                    .filter(|n| n.group_id.as_deref() == Some(group_id.as_str()))
                    .map(node_center)
                    .collect();
                if let Some(center) = average_center(&pts) {
                    return Some(center);
                }
            }
        }
    }
    delta_cursor_center(delta)
}

fn optional_cursor_meta(args: &Value) -> (Option<String>, Option<String>) {
    let sheet_id = args
        .get("sheetId")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToOwned::to_owned);
    let peer_name = args
        .get("peerName")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToOwned::to_owned);
    (sheet_id, peer_name)
}

fn required_finite_f64(args: &Value, key: &str) -> Result<f64, String> {
    let value = args
        .get(key)
        .and_then(Value::as_f64)
        .ok_or_else(|| format!("Missing required finite number '{key}'"))?;
    if !value.is_finite() {
        return Err(format!("Field '{key}' must be a finite number"));
    }
    Ok(value)
}

fn validate_style_patch(style: &ShapeStylePatch) -> Result<(), String> {
    if let Some(w) = style.stroke_width {
        if w < 0.0 {
            return Err("ShapeStylePatch.strokeWidth must be >= 0".to_string());
        }
    }
    if let Some(r) = style.border_radius {
        if r < 0.0 {
            return Err("ShapeStylePatch.borderRadius must be >= 0".to_string());
        }
    }
    if let Some(size) = style.font_size {
        if size < 1.0 {
            return Err("ShapeStylePatch.fontSize must be >= 1".to_string());
        }
    }
    if let Some(opacity) = style.opacity {
        if !(0.0..=1.0).contains(&opacity) {
            return Err("ShapeStylePatch.opacity must be between 0.0 and 1.0".to_string());
        }
    }
    Ok(())
}

fn validate_board_command(command: &BoardCommand) -> Result<(), String> {
    match command {
        BoardCommand::CreateShape { node } => {
            validate_shape_node(node).map_err(|err| err.to_string())
        }
        BoardCommand::CreateShapes { nodes } => nodes
            .iter()
            .try_for_each(|node| validate_shape_node(node).map_err(|err| err.to_string())),
        BoardCommand::CommitTransform { transforms } => {
            for t in transforms {
                if t.id.trim().is_empty() {
                    return Err("ShapeTransform.id must not be empty".to_string());
                }
                if t.width < 0.0 || t.height < 0.0 {
                    return Err(format!(
                        "ShapeTransform '{}' has negative dimensions",
                        t.id
                    ));
                }
            }
            Ok(())
        }
        BoardCommand::UpdateProps { id, patch } => {
            if id.trim().is_empty() {
                return Err("UpdateProps.id must not be empty".to_string());
            }
            if let Some(style) = &patch.style {
                validate_style_patch(style)?;
            }
            Ok(())
        }
        BoardCommand::DeleteShapes { ids } => {
            if ids.iter().any(|id| id.trim().is_empty()) {
                return Err("DeleteShapes.ids must not contain empty IDs".to_string());
            }
            Ok(())
        }
        BoardCommand::ReorderLayer { id, .. } => {
            if id.trim().is_empty() {
                return Err("ReorderLayer.id must not be empty".to_string());
            }
            Ok(())
        }
        BoardCommand::Group { ids, .. } => {
            if ids.is_empty() || ids.iter().any(|id| id.trim().is_empty()) {
                return Err("Group.ids must contain non-empty IDs".to_string());
            }
            Ok(())
        }
        BoardCommand::Ungroup { group_id } => {
            if group_id.trim().is_empty() {
                return Err("Ungroup.groupId must not be empty".to_string());
            }
            Ok(())
        }
    }
}

fn required_string(args: &Value, key: &str) -> Result<String, String> {
    args.get(key)
        .and_then(Value::as_str)
        .map(ToOwned::to_owned)
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(|| format!("Missing required non-empty string '{key}'"))
}

fn node_kind_str(node: &ShapeNode) -> &'static str {
    match node.kind {
        fsd_contract::ShapeKind::Frame => "frame",
        fsd_contract::ShapeKind::Rect => "rect",
        fsd_contract::ShapeKind::Text => "text",
        fsd_contract::ShapeKind::Button => "button",
        fsd_contract::ShapeKind::Input => "input",
        fsd_contract::ShapeKind::Image => "image",
        fsd_contract::ShapeKind::Navbar => "navbar",
        fsd_contract::ShapeKind::Ellipse => "ellipse",
        fsd_contract::ShapeKind::Triangle => "triangle",
        fsd_contract::ShapeKind::Diamond => "diamond",
        fsd_contract::ShapeKind::Hexagon => "hexagon",
        fsd_contract::ShapeKind::Star => "star",
        fsd_contract::ShapeKind::Note => "note",
    }
}

fn jsonrpc_result(id: Value, result: Value) -> Value {
    json!({
        "jsonrpc": JSONRPC_VERSION,
        "id": id,
        "result": result,
    })
}

fn jsonrpc_error(id: Value, code: i32, message: impl Into<String>) -> Value {
    json!({
        "jsonrpc": JSONRPC_VERSION,
        "id": id,
        "error": {
            "code": code,
            "message": message.into(),
        }
    })
}

fn tool_success(payload: Value) -> Value {
    let text = serde_json::to_string_pretty(&payload).unwrap_or_else(|_| payload.to_string());
    json!({
        "content": [{ "type": "text", "text": text }],
        "structuredContent": payload,
        "isError": false,
    })
}

fn tool_error(message: String) -> Value {
    json!({
        "content": [{ "type": "text", "text": message }],
        "isError": true,
    })
}

fn tool_definitions() -> Value {
    let shape_kind_schema = json!({
        "type": "string",
        "enum": ["frame", "rect", "text", "button", "input", "image", "navbar", "ellipse", "triangle", "diamond", "hexagon", "star", "note"]
    });
    let board_id_prop = json!({
        "type": "string",
        "description": "Local FSD board ID"
    });
    json!([
        {
            "name": "list_boards",
            "description": "List local FSD boards (BoardMeta) within server scope.",
            "inputSchema": { "type": "object", "properties": {}, "additionalProperties": false },
            "annotations": { "readOnlyHint": true }
        },
        {
            "name": "get_board",
            "description": "Read a board snapshot (BoardMeta, ShapeNode list, DocumentSnapshot list) and effective access role.",
            "inputSchema": {
                "type": "object",
                "properties": { "boardId": board_id_prop },
                "required": ["boardId"],
                "additionalProperties": false
            },
            "annotations": { "readOnlyHint": true }
        },
        {
            "name": "list_shapes",
            "description": "List ShapeNode entries on a board with optional kind/groupId filters.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "boardId": board_id_prop,
                    "kind": shape_kind_schema,
                    "groupId": { "type": "string" }
                },
                "required": ["boardId"],
                "additionalProperties": false
            },
            "annotations": { "readOnlyHint": true }
        },
        {
            "name": "list_snapshots",
            "description": "List saved DocumentSnapshot summaries for a board.",
            "inputSchema": {
                "type": "object",
                "properties": { "boardId": board_id_prop },
                "required": ["boardId"],
                "additionalProperties": false
            },
            "annotations": { "readOnlyHint": true }
        },
        {
            "name": "get_undo_redo_state",
            "description": "Check whether undo/redo steps are available for a board.",
            "inputSchema": {
                "type": "object",
                "properties": { "boardId": board_id_prop },
                "required": ["boardId"],
                "additionalProperties": false
            },
            "annotations": { "readOnlyHint": true }
        },
        {
            "name": "dispatch_command",
            "description": "Execute any fsd-contract BoardCommand through RBAC guard and Loro CRDT.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "boardId": board_id_prop,
                    "command": {
                        "type": "object",
                        "description": "Tagged BoardCommand (CreateShape, CreateShapes, CommitTransform, UpdateProps, DeleteShapes, ReorderLayer, Group, Ungroup)",
                        "required": ["type"]
                    }
                },
                "required": ["boardId", "command"],
                "additionalProperties": false
            },
            "annotations": { "readOnlyHint": false }
        },
        {
            "name": "create_shape",
            "description": "Create or replace a validated ShapeNode via BoardCommand::CreateShape (requires Can edit).",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "boardId": board_id_prop,
                    "node": {
                        "type": "object",
                        "description": "fsd-contract ShapeNode",
                        "required": ["id", "kind", "x", "y", "width", "height", "zIndex", "style", "locked", "visible", "name"]
                    }
                },
                "required": ["boardId", "node"],
                "additionalProperties": false
            },
            "annotations": { "readOnlyHint": false }
        },
        {
            "name": "update_shape",
            "description": "Patch ShapeNode properties via BoardCommand::UpdateProps (requires Can edit).",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "boardId": board_id_prop,
                    "id": { "type": "string" },
                    "patch": { "type": "object", "description": "fsd-contract ShapePropsPatch" }
                },
                "required": ["boardId", "id", "patch"],
                "additionalProperties": false
            },
            "annotations": { "readOnlyHint": false }
        },
        {
            "name": "delete_shapes",
            "description": "Delete ShapeNodes by ID via BoardCommand::DeleteShapes (requires Can edit).",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "boardId": board_id_prop,
                    "ids": { "type": "array", "items": { "type": "string" } }
                },
                "required": ["boardId", "ids"],
                "additionalProperties": false
            },
            "annotations": { "readOnlyHint": false }
        },
        {
            "name": "create_snapshot",
            "description": "Create a manual DocumentSnapshot for recovery/version history (requires Can edit).",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "boardId": board_id_prop,
                    "label": { "type": "string" }
                },
                "required": ["boardId"],
                "additionalProperties": false
            },
            "annotations": { "readOnlyHint": false }
        },
        {
            "name": "restore_snapshot",
            "description": "Restore a board to a saved DocumentSnapshot via CRDT delta (requires Can edit).",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "boardId": board_id_prop,
                    "snapshotId": { "type": "string" }
                },
                "required": ["boardId", "snapshotId"],
                "additionalProperties": false
            },
            "annotations": { "readOnlyHint": false }
        },
        {
            "name": "undo_board",
            "description": "Undo the last local CRDT operation on a board (requires Can edit).",
            "inputSchema": {
                "type": "object",
                "properties": { "boardId": board_id_prop },
                "required": ["boardId"],
                "additionalProperties": false
            },
            "annotations": { "readOnlyHint": false }
        },
        {
            "name": "redo_board",
            "description": "Redo the last undone local CRDT operation on a board (requires Can edit).",
            "inputSchema": {
                "type": "object",
                "properties": { "boardId": board_id_prop },
                "required": ["boardId"],
                "additionalProperties": false
            },
            "annotations": { "readOnlyHint": false }
        },
        {
            "name": "move_cursor",
            "description": "Move the live AI cursor on a board and broadcast it to P2P teammates (requires Can edit and running desktop app for live UI display).",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "boardId": board_id_prop,
                    "x": { "type": "number" },
                    "y": { "type": "number" },
                    "sheetId": { "type": "string" },
                    "peerName": { "type": "string" }
                },
                "required": ["boardId", "x", "y"],
                "additionalProperties": false
            },
            "annotations": { "readOnlyHint": false }
        }
    ])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::fsd::persist_board_files;
    use crate::commands::p2p::{P2pRoomEntry, RoomTabMeta};
    use fsd_contract::{BoardDocument, ShapeKind, ShapeStyle, CURRENT_SCHEMA_VERSION};
    use fsd_core::utils::save_doc_to_disk_sync;
    use loro::LoroDoc;
    use std::collections::{HashMap, HashSet};
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_root(prefix: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir().join(format!("{prefix}-{nanos}"))
    }

    fn make_node(id: &str, kind: ShapeKind, x: f64, y: f64, text: Option<&str>) -> ShapeNode {
        ShapeNode {
            id: id.to_string(),
            kind,
            x,
            y,
            width: 120.0,
            height: 44.0,
            rotation: 0.0,
            z_index: 1,
            style: ShapeStyle {
                fill: Some("#ffffff".to_string()),
                stroke: Some("#111827".to_string()),
                stroke_width: 1.0,
                border_radius: 6.0,
                font_size: 14.0,
                opacity: 1.0,
                ..ShapeStyle::default()
            },
            locked: false,
            visible: true,
            group_id: None,
            name: format!("Node {id}"),
            text: text.map(ToOwned::to_owned),
            asset_ref: None,
        }
    }

    fn seed_board(root: &Path, board_id: &str, title: &str, nodes: Vec<ShapeNode>) {
        let board_dir = root.join("boards").join(board_id);
        fs::create_dir_all(&board_dir).unwrap();
        let meta = BoardMeta {
            id: board_id.to_string(),
            title: title.to_string(),
            schema_version: CURRENT_SCHEMA_VERSION,
            app_version: "0.1.0".to_string(),
            created_at: "2026-12-27T00:00:00Z".to_string(),
            updated_at: "2026-12-27T00:00:00Z".to_string(),
        };
        let document = BoardDocument {
            nodes,
            snapshots: Vec::new(),
            tabs: None,
            active_tab_id: None,
        };
        persist_board_files(&board_dir, &meta, &document).unwrap();
        let doc = LoroDoc::new();
        let map = doc.get_map("nodes");
        for node in &document.nodes {
            let val = serde_json::to_value(node).unwrap();
            let loro_val = loro::LoroValue::from(
                serde_json::from_value::<HashMap<String, loro::LoroValue>>(val).unwrap(),
            );
            map.insert(&node.id, loro_val).unwrap();
        }
        doc.commit();
        save_doc_to_disk_sync(&doc, &board_dir.join("document.loro")).unwrap();
    }

    fn room_entry(role: BoardAccessRole, tabs: Option<Vec<RoomTabMeta>>) -> P2pRoomEntry {
        P2pRoomEntry {
            topic_hex: "aa".repeat(32),
            join_code: "fsd-invite:test".to_string(),
            local_peer_id: "peer-local".to_string(),
            owner_peer_id: Some("peer-owner".to_string()),
            local_role: role,
            peers: HashMap::new(),
            board_title: Some("Shared".to_string()),
            use_remote_title: false,
            tabs,
            snapshots_migrated: false,
            connected_peers: HashSet::new(),
        }
    }

    async fn call_json_rpc(server: &McpServer, req: Value) -> Value {
        let raw = serde_json::to_string(&req).unwrap();
        server
            .handle_message(&raw)
            .await
            .expect("request with id must return a response")
    }

    #[tokio::test]
    async fn mcp_handshake_tools_list_and_errors() {
        let root = temp_root("fsd-mcp-handshake");
        let server = McpServer::new(
            AppState::new(root.clone()),
            P2pRoomState::with_data_root(&root),
            None,
        )
        .unwrap();

        let init = call_json_rpc(
            &server,
            json!({
                "jsonrpc": "2.0",
                "id": 1,
                "method": "initialize",
                "params": { "protocolVersion": MCP_PROTOCOL_VERSION }
            }),
        )
        .await;
        assert_eq!(init["result"]["serverInfo"]["name"], "fsd-mcp");
        assert_eq!(init["result"]["protocolVersion"], MCP_PROTOCOL_VERSION);

        // Notification returns None.
        assert!(server
            .handle_message(r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#)
            .await
            .is_none());

        let ping = call_json_rpc(&server, json!({ "jsonrpc": "2.0", "id": 2, "method": "ping" })).await;
        assert_eq!(ping["result"], json!({}));

        let tools = call_json_rpc(
            &server,
            json!({ "jsonrpc": "2.0", "id": 3, "method": "tools/list" }),
        )
        .await;
        let names: Vec<&str> = tools["result"]["tools"]
            .as_array()
            .unwrap()
            .iter()
            .map(|t| t["name"].as_str().unwrap())
            .collect();
        for expected in [
            "list_boards",
            "get_board",
            "list_shapes",
            "list_snapshots",
            "dispatch_command",
            "create_shape",
            "update_shape",
            "delete_shapes",
            "create_snapshot",
            "restore_snapshot",
            "undo_board",
            "redo_board",
            "move_cursor",
        ] {
            assert!(names.contains(&expected), "missing tool: {expected}");
        }

        let bad_json = server.handle_message("{broken").await.unwrap();
        assert_eq!(bad_json["error"]["code"], ERR_PARSE);

        let missing = call_json_rpc(
            &server,
            json!({ "jsonrpc": "2.0", "id": 4, "method": "unknown/method" }),
        )
        .await;
        assert_eq!(missing["error"]["code"], ERR_METHOD_NOT_FOUND);

        let _ = fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn mcp_read_tools_and_scope_guard_never_create_phantom_boards() {
        let root = temp_root("fsd-mcp-read-scope");
        seed_board(
            &root,
            "board-a",
            "Alpha",
            vec![
                make_node("btn-1", ShapeKind::Button, 10.0, 20.0, Some("Save")),
                make_node("txt-1", ShapeKind::Text, 50.0, 80.0, Some("Hello")),
            ],
        );
        seed_board(&root, "board-b", "Beta", Vec::new());

        let server = McpServer::new(
            AppState::new(root.clone()),
            P2pRoomState::with_data_root(&root),
            Some("board-a".to_string()),
        )
        .unwrap();

        let listed = server.call_tool("list_boards", json!({})).await.unwrap();
        let boards = listed["boards"].as_array().unwrap();
        assert_eq!(boards.len(), 1);
        assert_eq!(boards[0]["id"], "board-a");

        let board = server
            .call_tool("get_board", json!({ "boardId": "board-a" }))
            .await
            .unwrap();
        assert_eq!(board["role"], "can_edit");
        assert_eq!(board["snapshot"]["meta"]["title"], "Alpha");
        assert_eq!(board["snapshot"]["nodes"].as_array().unwrap().len(), 2);

        let filtered = server
            .call_tool(
                "list_shapes",
                json!({ "boardId": "board-a", "kind": "button" }),
            )
            .await
            .unwrap();
        assert_eq!(filtered["count"], 1);
        assert_eq!(filtered["nodes"][0]["id"], "btn-1");

        // Out-of-scope board is rejected.
        assert!(server
            .call_tool("get_board", json!({ "boardId": "board-b" }))
            .await
            .is_err());
        assert!(server
            .call_tool("delete_shapes", json!({ "boardId": "board-b", "ids": ["x"] }))
            .await
            .is_err());

        // Non-existent board does not create phantom directory on disk.
        let unscoped = McpServer::new(
            AppState::new(root.clone()),
            P2pRoomState::with_data_root(&root),
            None,
        )
        .unwrap();
        assert!(unscoped
            .call_tool("get_board", json!({ "boardId": "ghost-board" }))
            .await
            .is_err());
        assert!(!root.join("boards").join("ghost-board").exists());

        let _ = fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn mcp_write_tools_reject_can_view_and_kicked_without_mutating_state_disk_or_loro() {
        let root = temp_root("fsd-mcp-rbac");
        seed_board(
            &root,
            "board-ro",
            "Read Only",
            vec![make_node("n1", ShapeKind::Rect, 10.0, 10.0, None)],
        );
        seed_board(
            &root,
            "board-ro-t2",
            "Read Only Tab 2",
            vec![make_node("n2", ShapeKind::Text, 20.0, 20.0, Some("Hi"))],
        );
        seed_board(&root, "board-kicked", "Kicked", Vec::new());

        let app_state = AppState::new(root.clone());
        let room_state = P2pRoomState::with_data_root(&root);
        {
            let mut rooms = room_state.rooms_by_board.write().await;
            rooms.insert(
                "board-ro".to_string(),
                room_entry(
                    BoardAccessRole::CanView,
                    Some(vec![
                        RoomTabMeta {
                            id: "board-ro".to_string(),
                            title: "Tab 1".to_string(),
                            order: 0,
                        },
                        RoomTabMeta {
                            id: "board-ro-t2".to_string(),
                            title: "Tab 2".to_string(),
                            order: 1,
                        },
                    ]),
                ),
            );
            rooms.insert(
                "board-kicked".to_string(),
                room_entry(BoardAccessRole::Kicked, None),
            );
        }

        // Warm board into AppState and capture exact before-state (disk bytes + Loro oplog vv).
        let before_snap = app_state.open_board_async("board-ro").await.unwrap();
        let (before_doc, _) = app_state.get_local_loro_snapshot("board-ro").await.unwrap();
        let before_vv = before_doc.oplog_vv();
        let board_dir = root.join("boards").join("board-ro");
        let before_manifest = fs::read(board_dir.join("manifest.json")).unwrap();
        let before_document = fs::read(board_dir.join("document.json")).unwrap();
        let before_loro = fs::read(board_dir.join("document.loro")).unwrap();

        let server = McpServer::new(app_state.clone(), room_state, None).unwrap();

        let new_node = make_node("n-new", ShapeKind::Button, 5.0, 5.0, Some("Nope"));
        let attempts = vec![
            ("create_shape", json!({ "boardId": "board-ro", "node": new_node })),
            (
                "update_shape",
                json!({ "boardId": "board-ro", "id": "n1", "patch": { "name": "Hacked" } }),
            ),
            ("delete_shapes", json!({ "boardId": "board-ro", "ids": ["n1"] })),
            (
                "dispatch_command",
                json!({ "boardId": "board-ro", "command": { "type": "DeleteShapes", "ids": ["n1"] } }),
            ),
            ("create_snapshot", json!({ "boardId": "board-ro", "label": "Blocked" })),
            (
                "restore_snapshot",
                json!({ "boardId": "board-ro", "snapshotId": "snap-1" }),
            ),
            ("undo_board", json!({ "boardId": "board-ro" })),
            ("redo_board", json!({ "boardId": "board-ro" })),
            // Secondary tab inherits CanView from parent room.
            ("delete_shapes", json!({ "boardId": "board-ro-t2", "ids": ["n2"] })),
            // Kicked role is also rejected.
            (
                "create_shape",
                json!({ "boardId": "board-kicked", "node": make_node("nk", ShapeKind::Rect, 0.0, 0.0, None) }),
            ),
        ];

        for (tool, args) in attempts {
            let res = call_json_rpc(
                &server,
                json!({
                    "jsonrpc": "2.0",
                    "id": 99,
                    "method": "tools/call",
                    "params": { "name": tool, "arguments": args }
                }),
            )
            .await;
            assert_eq!(
                res["result"]["isError"], true,
                "tool '{tool}' must reject CanView/Kicked"
            );
        }

        // Verify zero mutation to AppState, disk files, or LoroDoc.
        let after_snap = app_state.open_board_async("board-ro").await.unwrap();
        let (after_doc, _) = app_state.get_local_loro_snapshot("board-ro").await.unwrap();
        assert_eq!(after_snap, before_snap);
        assert_eq!(after_doc.oplog_vv(), before_vv);
        assert_eq!(fs::read(board_dir.join("manifest.json")).unwrap(), before_manifest);
        assert_eq!(fs::read(board_dir.join("document.json")).unwrap(), before_document);
        assert_eq!(fs::read(board_dir.join("document.loro")).unwrap(), before_loro);

        let _ = fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn mcp_write_tools_can_edit_crdt_delta_undo_redo_and_snapshot_roundtrip() {
        let root = temp_root("fsd-mcp-rw");
        seed_board(&root, "board-rw", "Editable", Vec::new());

        let app_state = AppState::new(root.clone());
        let room_state = P2pRoomState::with_data_root(&root);
        room_state
            .rooms_by_board
            .write()
            .await
            .insert("board-rw".to_string(), room_entry(BoardAccessRole::CanEdit, None));

        let server = McpServer::new(app_state.clone(), room_state, None).unwrap();

        // CreateShape produces BoardDelta.added and updates LoroDoc.
        let created = server
            .call_tool(
                "create_shape",
                json!({
                    "boardId": "board-rw",
                    "node": make_node("btn-save", ShapeKind::Button, 24.0, 48.0, Some("Lưu"))
                }),
            )
            .await
            .unwrap();
        assert_eq!(created["delta"]["added"].as_array().unwrap().len(), 1);
        assert_eq!(created["delta"]["added"][0]["id"], "btn-save");
        assert_eq!(created["undoRedo"]["canUndo"], true);

        // UpdateShape produces BoardDelta.updated.
        let updated = server
            .call_tool(
                "update_shape",
                json!({
                    "boardId": "board-rw",
                    "id": "btn-save",
                    "patch": { "text": "Xác nhận", "style": { "opacity": 0.85 } }
                }),
            )
            .await
            .unwrap();
        assert_eq!(updated["delta"]["updated"][0]["text"], "Xác nhận");

        // Snapshot before deleting.
        let snap = server
            .call_tool(
                "create_snapshot",
                json!({ "boardId": "board-rw", "label": "Before delete" }),
            )
            .await
            .unwrap();
        let snap_id = snap["snapshot"]["id"].as_str().unwrap().to_string();

        // DeleteShapes produces BoardDelta.removedIds.
        let deleted = server
            .call_tool(
                "delete_shapes",
                json!({ "boardId": "board-rw", "ids": ["btn-save"] }),
            )
            .await
            .unwrap();
        assert_eq!(deleted["delta"]["removedIds"], json!(["btn-save"]));
        assert_eq!(
            deleted["snapshot"]["nodes"].as_array().unwrap().len(),
            0
        );

        // Undo brings shape back; redo deletes it again.
        let undone = server
            .call_tool("undo_board", json!({ "boardId": "board-rw" }))
            .await
            .unwrap();
        assert_eq!(undone["result"]["applied"], true);
        assert_eq!(undone["result"]["snapshot"]["nodes"].as_array().unwrap().len(), 1);

        let redone = server
            .call_tool("redo_board", json!({ "boardId": "board-rw" }))
            .await
            .unwrap();
        assert_eq!(redone["result"]["applied"], true);
        assert_eq!(redone["result"]["snapshot"]["nodes"].as_array().unwrap().len(), 0);

        // Restore snapshot recovers the node and emits BoardDelta.added.
        let restored = server
            .call_tool(
                "restore_snapshot",
                json!({ "boardId": "board-rw", "snapshotId": snap_id }),
            )
            .await
            .unwrap();
        assert_eq!(restored["delta"]["added"][0]["id"], "btn-save");
        assert_eq!(restored["delta"]["added"][0]["text"], "Xác nhận");

        let snapshots = server
            .call_tool("list_snapshots", json!({ "boardId": "board-rw" }))
            .await
            .unwrap();
        assert!(snapshots["snapshots"]
            .as_array()
            .unwrap()
            .iter()
            .any(|s| s["id"] == snap_id));

        // Fresh AppState reload verifies durable disk & Loro round-trip.
        let reloaded = AppState::new(root.clone())
            .open_board_async("board-rw")
            .await
            .unwrap();
        assert_eq!(reloaded.nodes.len(), 1);
        assert_eq!(reloaded.nodes[0].id, "btn-save");
        assert_eq!(reloaded.nodes[0].text.as_deref(), Some("Xác nhận"));

        let _ = fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn mcp_validates_contract_and_stream_loop() {
        let root = temp_root("fsd-mcp-contract");
        seed_board(&root, "b1", "Contract", Vec::new());
        let server = McpServer::new(
            AppState::new(root.clone()),
            P2pRoomState::with_data_root(&root),
            None,
        )
        .unwrap();

        let mut bad_node = make_node("bad", ShapeKind::Rect, 0.0, 0.0, None);
        bad_node.width = -10.0;
        assert!(server
            .call_tool("create_shape", json!({ "boardId": "b1", "node": bad_node }))
            .await
            .is_err());

        assert!(server
            .call_tool("get_board", json!({ "boardId": "../escape" }))
            .await
            .is_err());

        let input = concat!(
            "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"initialize\",\"params\":{\"protocolVersion\":\"2024-11-05\"}}\n",
            "{\"jsonrpc\":\"2.0\",\"method\":\"notifications/initialized\"}\n",
            "{\"jsonrpc\":\"2.0\",\"id\":2,\"method\":\"tools/call\",\"params\":{\"name\":\"list_boards\",\"arguments\":{}}}\n"
        );
        let mut output = Vec::new();
        server
            .serve_stream(std::io::Cursor::new(input.as_bytes()), &mut output)
            .await
            .unwrap();
        let lines: Vec<&str> = std::str::from_utf8(&output).unwrap().lines().collect();
        assert_eq!(lines.len(), 2);
        let second: Value = serde_json::from_str(lines[1]).unwrap();
        assert_eq!(second["id"], 2);
        assert_eq!(second["result"]["structuredContent"]["boards"][0]["id"], "b1");

        let _ = fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn mcp_move_cursor_rbac_validation_and_target_math() {
        let root = temp_root("fsd-mcp-cursor");
        seed_board(
            &root,
            "board-ro",
            "Read Only",
            vec![make_node("n1", ShapeKind::Rect, 100.0, 200.0, None)],
        );
        seed_board(&root, "board-rw", "Editable", Vec::new());

        let app_state = AppState::new(root.clone());
        let room_state = P2pRoomState::with_data_root(&root);
        {
            let mut rooms = room_state.rooms_by_board.write().await;
            rooms.insert("board-ro".to_string(), room_entry(BoardAccessRole::CanView, None));
            rooms.insert("board-rw".to_string(), room_entry(BoardAccessRole::CanEdit, None));
        }

        let server = McpServer::new(app_state, room_state, None).unwrap();

        // CanView cannot spoof AI cursor movement.
        assert!(server
            .call_tool(
                "move_cursor",
                json!({ "boardId": "board-ro", "x": 10.0, "y": 20.0 })
            )
            .await
            .is_err());

        // Non-finite or missing coordinates are rejected.
        assert!(server
            .call_tool(
                "move_cursor",
                json!({ "boardId": "board-rw", "x": "bad", "y": 20.0 })
            )
            .await
            .is_err());

        // CanEdit succeeds and sanitizes peerName.
        let moved = server
            .call_tool(
                "move_cursor",
                json!({
                    "boardId": "board-rw",
                    "x": 320.0,
                    "y": 180.0,
                    "sheetId": "main",
                    "peerName": "  Claude  "
                }),
            )
            .await
            .unwrap();
        assert_eq!(moved["peerId"], AI_CURSOR_PEER_ID);
        assert_eq!(moved["peerName"], "Claude");
        assert_eq!(moved["x"], 320.0);
        assert_eq!(moved["y"], 180.0);
        assert_eq!(moved["sheetId"], "main");

        // Target math points at node center (100 + 120/2, 200 + 44/2) = (160, 222).
        let node = make_node("n1", ShapeKind::Button, 100.0, 200.0, None);
        assert_eq!(node_center(&node), (160.0, 222.0));
        let delta = BoardDelta {
            added: vec![node],
            updated: Vec::new(),
            removed_ids: Vec::new(),
        };
        assert_eq!(delta_cursor_center(&delta), Some((160.0, 222.0)));

        let _ = fs::remove_dir_all(&root);
    }
}
