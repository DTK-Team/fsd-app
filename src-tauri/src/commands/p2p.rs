use std::collections::HashMap;
use std::sync::Arc;

use fsd_contract::{BoardAccessRole, BoardDelta, BoardDocument};
use fsd_core::core::{CoreEvent, FSDCore, PeerPresence, RoomInvite, RoomRole};
use serde::{Deserialize, Serialize};
use specta::Type;
use tauri::{Emitter, Manager};
use tokio::sync::{mpsc, RwLock};

use super::fsd::AppState;

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct RoomPeerPresence {
    pub peer_id: String,
    pub display_name: String,
    pub role: BoardAccessRole,
    pub online: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct RoomShareState {
    pub join_code: String,
    pub role: BoardAccessRole,
    pub peers: Vec<RoomPeerPresence>,
    #[serde(default)]
    pub is_shared: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub board_title: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct CursorPublishPayload {
    pub peer_id: String,
    pub peer_name: String,
    pub x: f64,
    pub y: f64,
    pub selected_ids: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct P2pRoomEntry {
    pub topic_hex: String,
    pub join_code: String,
    pub local_peer_id: String,
    pub local_role: BoardAccessRole,
    pub peers: HashMap<String, RoomPeerPresence>,
    pub board_title: Option<String>,
    pub use_remote_title: bool,
}

#[derive(Clone, Default)]
pub struct P2pRoomState {
    pub rooms_by_board: Arc<RwLock<HashMap<String, P2pRoomEntry>>>,
    pub core: Arc<RwLock<Option<Arc<FSDCore>>>>,
}

impl P2pRoomState {
    pub async fn set_core(&self, core: Arc<FSDCore>) {
        *self.core.write().await = Some(core);
    }

    pub async fn require_core(&self) -> Result<Arc<FSDCore>, String> {
        self.core
            .read()
            .await
            .clone()
            .ok_or_else(|| "P2P engine đang khởi tạo, vui lòng thử lại sau vài giây.".to_string())
    }
}

// Hạ mọi role không phải Owner/Editor về CanView để tránh cấp nhầm quyền ghi ở ranh giới IPC.
pub fn map_room_role_to_access(role: RoomRole) -> BoardAccessRole {
    match role {
        RoomRole::Owner | RoomRole::Editor => BoardAccessRole::CanEdit,
        RoomRole::ReadOnly => BoardAccessRole::CanView,
    }
}

pub fn map_access_to_room_role(role: BoardAccessRole) -> RoomRole {
    match role {
        BoardAccessRole::CanEdit => RoomRole::Editor,
        BoardAccessRole::CanView => RoomRole::ReadOnly,
    }
}

fn normalize_display_name(display_name: Option<String>) -> String {
    display_name
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "You".to_string())
}

fn local_presence(peer_id: String, display_name: &str) -> PeerPresence {
    PeerPresence {
        peer_id,
        display_name: display_name.to_string(),
        color: "#18181b".to_string(),
    }
}

fn apply_role_changed(entry: &mut P2pRoomEntry, peer_id: &str, access: BoardAccessRole) {
    if let Some(peer) = entry.peers.get_mut(peer_id) {
        peer.role = access;
    }
    if peer_id == "local" || (!entry.local_peer_id.is_empty() && peer_id == entry.local_peer_id) {
        entry.local_role = access;
        if let Some(local_peer) = entry.peers.get_mut("local") {
            local_peer.role = access;
        }
    }
}

fn build_share_state(board_id: &str, entry: Option<&P2pRoomEntry>) -> RoomShareState {
    match entry {
        Some(room) => {
            let mut peers: Vec<RoomPeerPresence> = room.peers.values().cloned().collect();
            peers.sort_by(|a, b| a.peer_id.cmp(&b.peer_id));
            RoomShareState {
                join_code: room.join_code.clone(),
                role: room.local_role,
                peers,
                is_shared: true,
                board_title: if room.use_remote_title {
                    room.board_title.clone()
                } else {
                    None
                },
            }
        }
        None => RoomShareState {
            join_code: format!("fsd-room:{board_id}"),
            role: BoardAccessRole::CanEdit,
            peers: vec![RoomPeerPresence {
                peer_id: "local".to_string(),
                display_name: "You".to_string(),
                role: BoardAccessRole::CanEdit,
                online: true,
            }],
            is_shared: false,
            board_title: None,
        },
    }
}

async fn emit_peer_updates(
    app: &tauri::AppHandle,
    room_state: &P2pRoomState,
    topic_hex: &str,
    mut update: impl FnMut(&mut P2pRoomEntry),
) {
    let mut updates = Vec::new();
    let mut guard = room_state.rooms_by_board.write().await;
    for (board_id, entry) in guard.iter_mut().filter(|(_, e)| e.topic_hex == topic_hex) {
        update(entry);
        updates.push((board_id.clone(), build_share_state(board_id, Some(entry))));
    }
    drop(guard);
    for (board_id, state) in updates {
        let _ = app.emit(&format!("fsd://board/{board_id}/peers"), &state);
    }
}

// Chuyển CoreEvent từ FSDCore sang kênh event Tauri qua topic_hex để tránh kéo iroh_gossip vào src-tauri.
pub fn spawn_core_event_forwarder(
    app: tauri::AppHandle,
    room_state: P2pRoomState,
    app_state: AppState,
    mut event_rx: mpsc::UnboundedReceiver<CoreEvent>,
) {
    tauri::async_runtime::spawn(async move {
        while let Some(event) = event_rx.recv().await {
            match &event {
                CoreEvent::CursorMoved { topic_id, cursor } => {
                    let hex = FSDCore::topic_id_to_hex(topic_id);
                    let targets: Vec<(String, String)> = {
                        let guard = room_state.rooms_by_board.read().await;
                        guard
                            .iter()
                            .filter(|(_, e)| {
                                e.topic_hex == hex
                                    && (e.local_peer_id.is_empty()
                                        || e.local_peer_id != cursor.peer_id)
                            })
                            .map(|(board_id, e)| {
                                let name = e
                                    .peers
                                    .get(&cursor.peer_id)
                                    .map(|p| p.display_name.clone())
                                    .filter(|n| !n.trim().is_empty())
                                    .unwrap_or_else(|| cursor.peer_id.chars().take(8).collect());
                                (board_id.clone(), name)
                            })
                            .collect()
                    };
                    for (board_id, peer_name) in targets {
                        let payload = serde_json::json!({
                            "peerId": cursor.peer_id,
                            "peerName": peer_name,
                            "cursor": { "x": cursor.x, "y": cursor.y },
                            "selectedIds": [],
                            "draggingGhost": null,
                        });
                        let _ = app.emit(&format!("fsd://board/{board_id}/ephemeral"), &payload);
                    }
                }
                CoreEvent::DeltaApplied { topic_id, .. } => {
                    let hex = FSDCore::topic_id_to_hex(topic_id);
                    let (remote_title, remote_doc): (Option<String>, Option<BoardDocument>) =
                        match room_state.core.read().await.clone() {
                            Some(core) => match core.get_document_state(topic_id).await {
                                Some((title, val)) => {
                                    let doc = match serde_json::from_value::<BoardDocument>(val) {
                                        Ok(parsed) => Some(parsed),
                                        Err(err) => {
                                            eprintln!(
                                                "[p2p] giải mã BoardDocument từ peer thất bại: {err}"
                                            );
                                            None
                                        }
                                    };
                                    (title, doc)
                                }
                                None => (None, None),
                            },
                            None => (None, None),
                        };
                    let boards: Vec<(String, bool, Option<String>)> = {
                        let guard = room_state.rooms_by_board.read().await;
                        guard
                            .iter()
                            .filter(|(_, e)| e.topic_hex == hex)
                            .map(|(board_id, e)| {
                                (board_id.clone(), e.use_remote_title, e.board_title.clone())
                            })
                            .collect()
                    };
                    for (board_id, use_remote_title, prev_title) in boards {
                        if use_remote_title {
                            if let Some(ref next_title) = remote_title {
                                if prev_title.as_deref() != Some(next_title.as_str()) {
                                    if let Ok(meta) =
                                        app_state.rename_board_sync(&board_id, next_title)
                                    {
                                        let share_state = {
                                            let mut guard = room_state.rooms_by_board.write().await;
                                            if let Some(entry) = guard.get_mut(&board_id) {
                                                entry.board_title = Some(meta.title);
                                                Some(build_share_state(&board_id, Some(entry)))
                                            } else {
                                                None
                                            }
                                        };
                                        if let Some(state) = share_state {
                                            let _ = app
                                                .emit(&format!("fsd://board/{board_id}/peers"), &state);
                                        }
                                    }
                                }
                            }
                        }
                        if let Some(doc) = remote_doc.clone() {
                            if let Err(err) = app_state.apply_remote_document(&board_id, doc).await {
                                eprintln!(
                                    "[p2p] cập nhật board từ peer thất bại ({board_id}): {err}"
                                );
                            }
                        }
                        let payload = serde_json::json!({
                            "boardId": board_id,
                            "source": "peer",
                        });
                        let _ = app.emit(&format!("fsd://board/{board_id}/delta"), &payload);
                    }
                }
                CoreEvent::PresenceUpdated { topic_id, presence } => {
                    let hex = FSDCore::topic_id_to_hex(topic_id);
                    let clean_name = presence.display_name.trim().to_string();
                    if clean_name.is_empty() {
                        continue;
                    }
                    emit_peer_updates(&app, &room_state, &hex, |entry| {
                        if !entry.local_peer_id.is_empty() && presence.peer_id == entry.local_peer_id {
                            return;
                        }
                        let peer_entry =
                            entry.peers.entry(presence.peer_id.clone()).or_insert(RoomPeerPresence {
                                peer_id: presence.peer_id.clone(),
                                display_name: clean_name.clone(),
                                role: BoardAccessRole::CanView,
                                online: true,
                            });
                        peer_entry.display_name = clean_name.clone();
                        peer_entry.online = true;
                    })
                    .await;
                }
                CoreEvent::PeerJoined { topic_id, peer_id } => {
                    let hex = FSDCore::topic_id_to_hex(topic_id);
                    emit_peer_updates(&app, &room_state, &hex, |entry| {
                        let id = peer_id.to_string();
                        let peer_entry = entry.peers.entry(id.clone()).or_insert(RoomPeerPresence {
                            peer_id: id,
                            display_name: peer_id.to_string(),
                            role: BoardAccessRole::CanView,
                            online: true,
                        });
                        peer_entry.online = true;
                    })
                    .await;
                }
                CoreEvent::PeerLeft { topic_id, peer_id } => {
                    let hex = FSDCore::topic_id_to_hex(topic_id);
                    emit_peer_updates(&app, &room_state, &hex, |entry| {
                        if let Some(peer) = entry.peers.get_mut(&peer_id.to_string()) {
                            peer.online = false;
                        }
                    })
                    .await;
                }
                CoreEvent::RoleChanged { topic_id, peer_id, new_role } => {
                    let hex = FSDCore::topic_id_to_hex(topic_id);
                    let access = map_room_role_to_access(*new_role);
                    emit_peer_updates(&app, &room_state, &hex, |entry| {
                        apply_role_changed(entry, peer_id, access);
                    })
                    .await;
                }
                CoreEvent::SyncError { message, .. } => {
                    eprintln!("[p2p] sync error: {message}");
                }
                _ => {}
            }
        }
    });
}

pub async fn broadcast_board_delta(
    room_state: P2pRoomState,
    board_id: String,
    delta: BoardDelta,
) {
    let Some(topic_hex) = room_state
        .rooms_by_board
        .read()
        .await
        .get(&board_id)
        .map(|entry| entry.topic_hex.clone())
    else {
        return;
    };
    let Some(core) = room_state.core.read().await.clone() else {
        return;
    };
    let Ok(topic_id) = FSDCore::parse_topic_id_hex(&topic_hex) else {
        return;
    };
    let added = delta
        .added
        .into_iter()
        .filter_map(|n| serde_json::to_value(n).ok())
        .collect();
    let updated = delta
        .updated
        .into_iter()
        .filter_map(|n| serde_json::to_value(n).ok())
        .collect();
    if let Err(err) = core
        .apply_document_delta(&topic_id, added, updated, delta.removed_ids)
        .await
    {
        eprintln!("[p2p] gửi delta thất bại ({board_id}): {err}");
    }
}

pub async fn broadcast_board_title(room_state: P2pRoomState, board_id: String, title: String) {
    let (topic_hex, is_local_override) = {
        let mut guard = room_state.rooms_by_board.write().await;
        let Some(entry) = guard.get_mut(&board_id) else {
            return;
        };
        let was_remote = entry.use_remote_title;
        // Nếu người dùng chủ động đổi tên tệp thì ngừng tự động ghi đè theo tên từ phòng
        entry.use_remote_title = false;
        entry.board_title = Some(title.clone());
        (entry.topic_hex.clone(), was_remote)
    };
    if is_local_override {
        return;
    }
    let Some(core) = room_state.core.read().await.clone() else {
        return;
    };
    let Ok(topic_id) = FSDCore::parse_topic_id_hex(&topic_hex) else {
        return;
    };
    if let Err(err) = core.sync_room_title(&topic_id, &title).await {
        eprintln!("[p2p] gửi tên tệp thất bại ({board_id}): {err}");
    }
}

#[tauri::command]
pub async fn create_p2p_invite(
    app: tauri::AppHandle,
    room_state: tauri::State<'_, P2pRoomState>,
    board_id: String,
    display_name: Option<String>,
) -> Result<String, String> {
    let owner_name = normalize_display_name(display_name);
    if let Some(existing) = room_state.rooms_by_board.write().await.get_mut(&board_id) {
        if !existing.join_code.is_empty() {
            if owner_name != "You" {
                if let Some(local) = existing.peers.get_mut("local") {
                    local.display_name = owner_name;
                }
                let updated = build_share_state(&board_id, Some(existing));
                let _ = app.emit(&format!("fsd://board/{board_id}/peers"), &updated);
            }
            return Ok(existing.join_code.clone());
        }
    }
    let core = room_state.require_core().await?;
    let local_peer_id = core.endpoint.id().to_string();
    let (event_tx, event_rx) = mpsc::unbounded_channel();
    let topic_id = core
        .create_room(local_presence(local_peer_id.clone(), &owner_name), event_tx)
        .await
        .map_err(|e| e.to_string())?;
    let join_code = core
        .create_invite_code(&topic_id)
        .await
        .map_err(|e| e.to_string())?;
    let topic_hex = FSDCore::topic_id_to_hex(&topic_id);

    let app_state = app.state::<AppState>().inner().clone();
    let mut initial_title: Option<String> = None;
    if let Ok(snapshot) = app_state.open_board_sync(&board_id) {
        initial_title = Some(snapshot.meta.title.clone());
        let nodes = snapshot
            .nodes
            .into_iter()
            .filter_map(|n| serde_json::to_value(n).ok())
            .collect();
        let snapshots = snapshot
            .snapshots
            .into_iter()
            .filter_map(|s| serde_json::to_value(s).ok())
            .collect();
        if let Err(err) = core
            .seed_document_state(&topic_id, &snapshot.meta.title, nodes, snapshots)
            .await
        {
            eprintln!("[p2p] khởi tạo dữ liệu phòng thất bại ({board_id}): {err}");
        }
    }

    let mut peers = HashMap::new();
    peers.insert(
        "local".to_string(),
        RoomPeerPresence {
            peer_id: "local".to_string(),
            display_name: owner_name,
            role: BoardAccessRole::CanEdit,
            online: true,
        },
    );
    let entry = P2pRoomEntry {
        topic_hex,
        join_code: join_code.clone(),
        local_peer_id,
        local_role: BoardAccessRole::CanEdit,
        peers,
        board_title: initial_title,
        use_remote_title: false,
    };
    let share_state = build_share_state(&board_id, Some(&entry));
    room_state
        .rooms_by_board
        .write()
        .await
        .insert(board_id.clone(), entry);
    let _ = app.emit(&format!("fsd://board/{board_id}/peers"), &share_state);
    spawn_core_event_forwarder(app, room_state.inner().clone(), app_state, event_rx);
    Ok(join_code)
}

#[tauri::command]
pub async fn join_p2p_room(
    app: tauri::AppHandle,
    room_state: tauri::State<'_, P2pRoomState>,
    board_id: String,
    join_code: String,
    display_name: Option<String>,
    use_remote_title: Option<bool>,
) -> Result<(), String> {
    let trimmed = join_code.trim();
    if trimmed.is_empty() {
        return Err("joinCode không được rỗng".to_string());
    }
    RoomInvite::decode(trimmed).map_err(|_| "Mã mời P2P không hợp lệ.".to_string())?;
    let peer_name = normalize_display_name(display_name);
    let core = room_state.require_core().await?;
    let local_peer_id = core.endpoint.id().to_string();
    let (event_tx, event_rx) = mpsc::unbounded_channel();
    let topic_id = core
        .join_room_by_invite(
            trimmed,
            None,
            local_presence(local_peer_id.clone(), &peer_name),
            event_tx,
        )
        .await
        .map_err(|e| e.to_string())?;

    let app_state = app.state::<AppState>().inner().clone();
    let initial_role = map_room_role_to_access(core.get_my_role(&topic_id).await);
    let mut peers = HashMap::new();
    peers.insert(
        "local".to_string(),
        RoomPeerPresence {
            peer_id: "local".to_string(),
            display_name: peer_name,
            role: initial_role,
            online: true,
        },
    );
    let entry = P2pRoomEntry {
        topic_hex: FSDCore::topic_id_to_hex(&topic_id),
        join_code: trimmed.to_string(),
        local_peer_id,
        local_role: initial_role,
        peers,
        board_title: None,
        use_remote_title: use_remote_title.unwrap_or(false),
    };
    let share_state = build_share_state(&board_id, Some(&entry));
    room_state
        .rooms_by_board
        .write()
        .await
        .insert(board_id.clone(), entry);
    let _ = app.emit(&format!("fsd://board/{board_id}/peers"), &share_state);
    spawn_core_event_forwarder(app, room_state.inner().clone(), app_state, event_rx);
    Ok(())
}

#[tauri::command]
pub async fn update_p2p_cursor(
    room_state: tauri::State<'_, P2pRoomState>,
    board_id: String,
    payload: CursorPublishPayload,
) -> Result<(), String> {
    let Some(topic_hex) = room_state
        .rooms_by_board
        .read()
        .await
        .get(&board_id)
        .map(|e| e.topic_hex.clone())
    else {
        return Ok(());
    };
    let core = room_state.require_core().await?;
    let topic_id = FSDCore::parse_topic_id_hex(&topic_hex).map_err(|e| e.to_string())?;
    let _ = &payload.peer_id;
    core.update_cursor(&topic_id, payload.x, payload.y)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn get_p2p_room_state(
    room_state: tauri::State<'_, P2pRoomState>,
    board_id: String,
) -> Result<RoomShareState, String> {
    let guard = room_state.rooms_by_board.read().await;
    Ok(build_share_state(&board_id, guard.get(&board_id)))
}

#[tauri::command]
pub async fn set_p2p_peer_role(
    app: tauri::AppHandle,
    room_state: tauri::State<'_, P2pRoomState>,
    board_id: String,
    peer_id: String,
    role: BoardAccessRole,
) -> Result<RoomShareState, String> {
    let room_role = map_access_to_room_role(role);
    let topic_hex = room_state
        .rooms_by_board
        .read()
        .await
        .get(&board_id)
        .map(|e| e.topic_hex.clone())
        .ok_or_else(|| "Phòng P2P chưa được mở".to_string())?;
    let core = room_state.require_core().await?;
    let topic_id = FSDCore::parse_topic_id_hex(&topic_hex).map_err(|e| e.to_string())?;
    core.set_peer_role(&topic_id, &peer_id, room_role)
        .await
        .map_err(|err| format!("Không thể cập nhật quyền thành viên: {err}"))?;

    let state = {
        let mut guard = room_state.rooms_by_board.write().await;
        let entry = guard
            .get_mut(&board_id)
            .ok_or_else(|| "Phòng P2P chưa được mở".to_string())?;
        let peer = entry.peers.entry(peer_id.clone()).or_insert(RoomPeerPresence {
            peer_id: peer_id.clone(),
            display_name: peer_id.clone(),
            role,
            online: true,
        });
        peer.role = role;
        if peer_id == "local" || peer_id == entry.local_peer_id {
            entry.local_role = role;
            if let Some(local_peer) = entry.peers.get_mut("local") {
                local_peer.role = role;
            }
        }
        build_share_state(&board_id, Some(entry))
    };
    let _ = app.emit(&format!("fsd://board/{board_id}/peers"), &state);
    let _ = app.emit(
        &format!("fsd://board/{board_id}/delta"),
        serde_json::json!({ "boardId": board_id, "source": "local" }),
    );
    Ok(state)
}

#[tauri::command]
pub async fn close_p2p_room(
    app: tauri::AppHandle,
    room_state: tauri::State<'_, P2pRoomState>,
    board_id: String,
) -> Result<RoomShareState, String> {
    let removed = room_state.rooms_by_board.write().await.remove(&board_id);
    if let Some(entry) = removed {
        if let Some(core) = room_state.core.read().await.clone() {
            if let Ok(topic_id) = FSDCore::parse_topic_id_hex(&entry.topic_hex) {
                core.close_room(&topic_id).await;
            }
        }
    }
    let state = build_share_state(&board_id, None);
    let _ = app.emit(&format!("fsd://board/{board_id}/peers"), &state);
    Ok(state)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn role_mapping_matches_rbac_boundaries() {
        assert_eq!(map_room_role_to_access(RoomRole::Owner), BoardAccessRole::CanEdit);
        assert_eq!(map_room_role_to_access(RoomRole::Editor), BoardAccessRole::CanEdit);
        assert_eq!(map_room_role_to_access(RoomRole::ReadOnly), BoardAccessRole::CanView);

        assert_eq!(map_access_to_room_role(BoardAccessRole::CanEdit), RoomRole::Editor);
        assert_eq!(map_access_to_room_role(BoardAccessRole::CanView), RoomRole::ReadOnly);
    }

    #[test]
    fn normalize_display_name_trims_and_falls_back() {
        assert_eq!(normalize_display_name(None), "You");
        assert_eq!(normalize_display_name(Some("   ".to_string())), "You");
        assert_eq!(normalize_display_name(Some("  Lâm Thư ".to_string())), "Lâm Thư");
    }

    #[test]
    fn build_share_state_defaults_to_local_can_edit_and_sorts_peers() {
        let default_state = build_share_state("board-1", None);
        assert!(!default_state.is_shared);
        assert_eq!(default_state.join_code, "fsd-room:board-1");
        assert_eq!(default_state.role, BoardAccessRole::CanEdit);
        assert_eq!(default_state.peers.len(), 1);
        assert_eq!(default_state.peers[0].peer_id, "local");

        let mut peers = HashMap::new();
        peers.insert(
            "peer-b".to_string(),
            RoomPeerPresence {
                peer_id: "peer-b".to_string(),
                display_name: "B".to_string(),
                role: BoardAccessRole::CanView,
                online: true,
            },
        );
        peers.insert(
            "peer-a".to_string(),
            RoomPeerPresence {
                peer_id: "peer-a".to_string(),
                display_name: "A".to_string(),
                role: BoardAccessRole::CanEdit,
                online: true,
            },
        );
        let entry = P2pRoomEntry {
            topic_hex: "07".repeat(32),
            join_code: "fsd-invite:board-1".to_string(),
            local_peer_id: "endpoint-local".to_string(),
            local_role: BoardAccessRole::CanView,
            peers,
            board_title: None,
            use_remote_title: false,
        };
        let state = build_share_state("board-1", Some(&entry));
        assert!(state.is_shared);
        assert_eq!(state.role, BoardAccessRole::CanView);
        assert_eq!(state.peers[0].peer_id, "peer-a");
        assert_eq!(state.peers[1].peer_id, "peer-b");
    }

    #[test]
    fn apply_role_changed_updates_local_role_for_real_endpoint_id() {
        let mut peers = HashMap::new();
        peers.insert(
            "local".to_string(),
            RoomPeerPresence {
                peer_id: "local".to_string(),
                display_name: "Guest".to_string(),
                role: BoardAccessRole::CanView,
                online: true,
            },
        );
        let mut entry = P2pRoomEntry {
            topic_hex: "07".repeat(32),
            join_code: "fsd-invite:board-1".to_string(),
            local_peer_id: "08f75bd547d96b2c4734".to_string(),
            local_role: BoardAccessRole::CanView,
            peers,
            board_title: None,
            use_remote_title: false,
        };

        apply_role_changed(&mut entry, "other-peer", BoardAccessRole::CanEdit);
        assert_eq!(entry.local_role, BoardAccessRole::CanView);
        assert_eq!(entry.peers["local"].role, BoardAccessRole::CanView);

        apply_role_changed(&mut entry, "08f75bd547d96b2c4734", BoardAccessRole::CanEdit);
        assert_eq!(entry.local_role, BoardAccessRole::CanEdit);
        assert_eq!(entry.peers["local"].role, BoardAccessRole::CanEdit);
    }
}
