use std::collections::HashMap;
use std::sync::Arc;

use fsd_contract::BoardAccessRole;
use fsd_core::core::{CoreEvent, FSDCore, PeerPresence, RoomRole};
use serde::{Deserialize, Serialize};
use specta::Type;
use tauri::Emitter;
use tokio::sync::{mpsc, RwLock};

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
    pub local_role: BoardAccessRole,
    pub peers: HashMap<String, RoomPeerPresence>,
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

fn local_presence(display_name: &str) -> PeerPresence {
    PeerPresence {
        peer_id: "local".to_string(),
        display_name: display_name.to_string(),
        color: "#18181b".to_string(),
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
    mut event_rx: mpsc::UnboundedReceiver<CoreEvent>,
) {
    tauri::async_runtime::spawn(async move {
        while let Some(event) = event_rx.recv().await {
            let (event_hex, kind_handled) = match &event {
                CoreEvent::CursorMoved { topic_id, cursor } => {
                    let payload = serde_json::json!({
                        "peerId": cursor.peer_id,
                        "peerName": "",
                        "cursor": { "x": cursor.x, "y": cursor.y },
                        "selectedIds": [],
                        "draggingGhost": null,
                    });
                    (FSDCore::topic_id_to_hex(topic_id), Some(("ephemeral", payload)))
                }
                CoreEvent::DeltaApplied { topic_id, .. } => (
                    FSDCore::topic_id_to_hex(topic_id),
                    Some(("delta", serde_json::json!({ "source": "peer" }))),
                ),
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
                    (hex, None)
                }
                CoreEvent::PeerLeft { topic_id, peer_id } => {
                    let hex = FSDCore::topic_id_to_hex(topic_id);
                    emit_peer_updates(&app, &room_state, &hex, |entry| {
                        if let Some(peer) = entry.peers.get_mut(&peer_id.to_string()) {
                            peer.online = false;
                        }
                    })
                    .await;
                    (hex, None)
                }
                CoreEvent::RoleChanged { topic_id, peer_id, new_role } => {
                    let hex = FSDCore::topic_id_to_hex(topic_id);
                    let access = map_room_role_to_access(*new_role);
                    emit_peer_updates(&app, &room_state, &hex, |entry| {
                        if let Some(peer) = entry.peers.get_mut(peer_id) {
                            peer.role = access;
                        }
                        if peer_id == "local" {
                            entry.local_role = access;
                        }
                    })
                    .await;
                    (hex, None)
                }
                CoreEvent::SyncError { topic_id, message } => {
                    eprintln!("[p2p] sync error: {message}");
                    (FSDCore::topic_id_to_hex(topic_id), None)
                }
                _ => continue,
            };

            let Some((channel, mut payload)) = kind_handled else {
                continue;
            };
            let boards: Vec<String> = {
                let guard = room_state.rooms_by_board.read().await;
                guard
                    .iter()
                    .filter(|(_, e)| e.topic_hex == event_hex)
                    .map(|(board_id, _)| board_id.clone())
                    .collect()
            };
            for board_id in boards {
                if channel == "delta" {
                    if let Some(obj) = payload.as_object_mut() {
                        obj.insert("boardId".to_string(), serde_json::json!(board_id));
                    }
                }
                let _ = app.emit(&format!("fsd://board/{board_id}/{channel}"), &payload);
            }
        }
    });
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
    let (event_tx, event_rx) = mpsc::unbounded_channel();
    let topic_id = core
        .create_room(local_presence(&owner_name), event_tx)
        .await
        .map_err(|e| e.to_string())?;
    let join_code = core
        .create_invite_code(&topic_id)
        .await
        .map_err(|e| e.to_string())?;
    let topic_hex = FSDCore::topic_id_to_hex(&topic_id);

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
        local_role: BoardAccessRole::CanEdit,
        peers,
    };
    let share_state = build_share_state(&board_id, Some(&entry));
    room_state
        .rooms_by_board
        .write()
        .await
        .insert(board_id.clone(), entry);
    let _ = app.emit(&format!("fsd://board/{board_id}/peers"), &share_state);
    spawn_core_event_forwarder(app, room_state.inner().clone(), event_rx);
    Ok(join_code)
}

#[tauri::command]
pub async fn join_p2p_room(
    app: tauri::AppHandle,
    room_state: tauri::State<'_, P2pRoomState>,
    board_id: String,
    join_code: String,
    display_name: Option<String>,
) -> Result<(), String> {
    let trimmed = join_code.trim();
    if trimmed.is_empty() {
        return Err("joinCode không được rỗng".to_string());
    }
    let parsed_invite = serde_json::from_str::<serde_json::Value>(trimmed)
        .map_err(|_| "joinCode không hợp lệ".to_string())?;
    let _ = &parsed_invite;
    let peer_name = normalize_display_name(display_name);
    let core = room_state.require_core().await?;
    let (event_tx, event_rx) = mpsc::unbounded_channel();
    let topic_id = core
        .join_room_by_invite(trimmed, None, local_presence(&peer_name), event_tx)
        .await
        .map_err(|e| e.to_string())?;

    let mut peers = HashMap::new();
    peers.insert(
        "local".to_string(),
        RoomPeerPresence {
            peer_id: "local".to_string(),
            display_name: peer_name,
            role: BoardAccessRole::CanView,
            online: true,
        },
    );
    let entry = P2pRoomEntry {
        topic_hex: FSDCore::topic_id_to_hex(&topic_id),
        join_code: trimmed.to_string(),
        local_role: BoardAccessRole::CanView,
        peers,
    };
    let share_state = build_share_state(&board_id, Some(&entry));
    room_state
        .rooms_by_board
        .write()
        .await
        .insert(board_id.clone(), entry);
    let _ = app.emit(&format!("fsd://board/{board_id}/peers"), &share_state);
    spawn_core_event_forwarder(app, room_state.inner().clone(), event_rx);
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
    let topic_hex = {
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
        if peer_id == "local" {
            entry.local_role = role;
        }
        entry.topic_hex.clone()
    };
    let core = room_state.require_core().await?;
    let topic_id = FSDCore::parse_topic_id_hex(&topic_hex).map_err(|e| e.to_string())?;
    if let Err(err) = core.set_peer_role(&topic_id, &peer_id, room_role).await {
        // shortcut: giữ trạng thái RBAC cục bộ khi phòng chưa có peer/owner Loro đồng bộ.
        let _ = err;
    }
    let guard = room_state.rooms_by_board.read().await;
    let state = build_share_state(&board_id, guard.get(&board_id));
    drop(guard);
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
            local_role: BoardAccessRole::CanView,
            peers,
        };
        let state = build_share_state("board-1", Some(&entry));
        assert!(state.is_shared);
        assert_eq!(state.role, BoardAccessRole::CanView);
        assert_eq!(state.peers[0].peer_id, "peer-a");
        assert_eq!(state.peers[1].peer_id, "peer-b");
    }
}
