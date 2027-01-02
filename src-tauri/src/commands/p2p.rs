use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use fsd_contract::{
    BoardAccessRole, BoardDelta, BoardDocument, ConflictResolutionEntry, NodeConflict, ShapeNode,
    StorageWarning, StorageWarningKind,
};
use fsd_core::core::{
    CoreEvent, FSDCore, PeerPresence, RoomInvite, RoomRole, RoomSnapshotRecord, RoomTabState,
};
use fsd_core::utils::write_bytes_atomic_durable;
use serde::{Deserialize, Serialize};
use tauri::{Emitter, Manager};
use tokio::sync::{mpsc, Mutex, RwLock};

use super::fsd::AppState;

const P2P_ROOMS_FILE: &str = "p2p-rooms.json";
const P2P_CLOSED_TOPICS_FILE: &str = "p2p-closed-topics.json";
const MAX_PERSISTED_CLOSED_TOPICS: usize = 512;
const MAX_TRACKED_REMOTE_PEERS: usize = 256;
const MAX_PEER_DISPLAY_NAME_CHARS: usize = 80;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RoomTabMeta {
    pub id: String,
    pub title: String,
    pub order: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MergeConflictsResolvedPayload {
    pub resolved_count: usize,
    pub resolved_by: String,
    pub resolver_name: String,
    pub resolved_by_is_local: bool,
    pub concurrent: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RoomPeerPresence {
    pub peer_id: String,
    pub display_name: String,
    pub role: BoardAccessRole,
    pub online: bool,
    #[serde(default)]
    pub is_owner: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RoomShareState {
    pub join_code: String,
    pub role: BoardAccessRole,
    pub peers: Vec<RoomPeerPresence>,
    #[serde(default)]
    pub is_shared: bool,
    #[serde(default)]
    pub is_owner: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub board_title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tabs: Option<Vec<RoomTabMeta>>,
    /// Số peer từ xa đang kết nối P2P (`NeighborUp`), tách biệt với `peer.online` (`in_editor`).
    #[serde(default)]
    pub connected_peer_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CursorPublishPayload {
    pub peer_id: String,
    pub peer_name: String,
    pub x: f64,
    pub y: f64,
    pub selected_ids: Vec<String>,
    #[serde(default)]
    pub sheet_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct P2pRoomEntry {
    pub topic_hex: String,
    pub join_code: String,
    #[serde(default)]
    pub local_peer_id: String,
    #[serde(default)]
    pub owner_peer_id: Option<String>,
    pub local_role: BoardAccessRole,
    #[serde(default)]
    pub peers: HashMap<String, RoomPeerPresence>,
    #[serde(default)]
    pub board_title: Option<String>,
    #[serde(default)]
    pub use_remote_title: bool,
    #[serde(default)]
    pub tabs: Option<Vec<RoomTabMeta>>,
    /// Đã migrate snapshot cục bộ của máy này sang kênh đồng bộ P2P hay chưa.
    #[serde(default)]
    pub snapshots_migrated: bool,
    /// Tập peer ID đang kết nối P2P trong phiên hiện tại (không lưu xuống disk).
    #[serde(skip)]
    pub connected_peers: HashSet<String>,
}

impl P2pRoomEntry {
    pub fn is_local_owner(&self) -> bool {
        self.owner_peer_id.as_deref().is_some_and(|owner_id| {
            !self.local_peer_id.is_empty() && owner_id == self.local_peer_id
        })
    }
}

#[derive(Clone, Default)]
pub struct P2pRoomState {
    pub rooms_by_board: Arc<RwLock<HashMap<String, P2pRoomEntry>>>,
    pub active_boards: Arc<RwLock<std::collections::HashSet<String>>>,
    pub closed_topics: Arc<RwLock<HashSet<String>>>,
    pub core: Arc<RwLock<Option<Arc<FSDCore>>>>,
    pub store_path: Arc<RwLock<Option<PathBuf>>>,
    pub persist_lock: Arc<Mutex<()>>,
}

fn is_hex_endpoint_id(value: &str) -> bool {
    let trimmed = value.trim();
    trimmed.len() == 64 && trimmed.bytes().all(|b| b.is_ascii_hexdigit())
}

fn is_raw_peer_id(name: &str, peer_id: &str) -> bool {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return true;
    }
    if !peer_id.is_empty() && peer_id != "local" && trimmed.eq_ignore_ascii_case(peer_id.trim()) {
        return true;
    }
    is_hex_endpoint_id(trimmed)
}

fn is_generic_peer_name(name: &str) -> bool {
    matches!(name.trim(), "" | "You" | "Peer")
}

fn sanitize_persisted_room_entry(entry: &mut P2pRoomEntry) -> bool {
    let mut changed = false;
    if !entry.local_peer_id.is_empty()
        && entry.local_peer_id != "local"
        && entry.peers.remove(&entry.local_peer_id).is_some()
    {
        changed = true;
    }
    for (peer_id, peer) in entry.peers.iter_mut() {
        peer.online = peer_id == "local";
        if peer_id == "local" {
            if is_hex_endpoint_id(&peer.display_name) {
                peer.display_name = "You".to_string();
                changed = true;
            }
        } else if !peer.display_name.is_empty() && is_raw_peer_id(&peer.display_name, peer_id) {
            // Giữ lại key trong map để restore_persisted_rooms vẫn biết known_peer_ids khi reconnect,
            // nhưng xóa display_name là mã peer thô để không bao giờ hiển thị mã lên UI.
            peer.display_name.clear();
            changed = true;
        }
    }
    changed
}

fn load_persisted_rooms(path: &Path) -> HashMap<String, P2pRoomEntry> {
    let Ok(raw) = fs::read_to_string(path) else {
        return HashMap::new();
    };
    let mut rooms = match serde_json::from_str::<HashMap<String, P2pRoomEntry>>(&raw) {
        Ok(map) => map,
        Err(err) => {
            eprintln!("[p2p] không đọc được {P2P_ROOMS_FILE}: {err}");
            return HashMap::new();
        }
    };
    for entry in rooms.values_mut() {
        sanitize_persisted_room_entry(entry);
    }
    rooms
}

fn write_persisted_rooms(path: &Path, rooms: &HashMap<String, P2pRoomEntry>) -> Result<(), String> {
    let json = serde_json::to_string_pretty(rooms).map_err(|err| err.to_string())?;
    write_bytes_atomic_durable(path, json.as_bytes(), true).map_err(|err| err.to_string())
}

fn closed_topics_path_from_rooms_path(rooms_path: &Path) -> PathBuf {
    rooms_path.with_file_name(P2P_CLOSED_TOPICS_FILE)
}

fn load_closed_topics(path: &Path) -> HashSet<String> {
    let Ok(raw) = fs::read_to_string(path) else {
        return HashSet::new();
    };
    let Ok(list) = serde_json::from_str::<Vec<String>>(&raw) else {
        eprintln!("[p2p] không đọc được {P2P_CLOSED_TOPICS_FILE}");
        return HashSet::new();
    };
    list.into_iter()
        .map(|s| s.trim().to_ascii_lowercase())
        .filter(|s| !s.is_empty())
        .take(MAX_PERSISTED_CLOSED_TOPICS)
        .collect()
}

fn write_closed_topics(path: &Path, topics: &HashSet<String>) -> Result<(), String> {
    let mut sorted: Vec<String> = topics.iter().cloned().collect();
    sorted.sort();
    if sorted.len() > MAX_PERSISTED_CLOSED_TOPICS {
        sorted.drain(0..(sorted.len() - MAX_PERSISTED_CLOSED_TOPICS));
    }
    let json = serde_json::to_string_pretty(&sorted).map_err(|err| err.to_string())?;
    write_bytes_atomic_durable(path, json.as_bytes(), true).map_err(|err| err.to_string())
}

fn resolve_board_role(rooms: &HashMap<String, P2pRoomEntry>, board_id: &str) -> BoardAccessRole {
    if let Some(entry) = rooms.get(board_id) {
        return entry.local_role;
    }
    for entry in rooms.values() {
        if entry
            .tabs
            .as_deref()
            .is_some_and(|tabs| tabs.iter().any(|t| t.id == board_id))
        {
            return entry.local_role;
        }
    }
    BoardAccessRole::CanEdit
}

fn check_board_can_edit(rooms: &HashMap<String, P2pRoomEntry>, board_id: &str) -> Result<(), String> {
    match resolve_board_role(rooms, board_id) {
        BoardAccessRole::CanEdit => Ok(()),
        BoardAccessRole::Kicked => {
            Err("Bạn đã bị chủ phòng đuổi khỏi phòng này.".to_string())
        }
        BoardAccessRole::CanView => Err("Bạn chỉ có quyền xem trong phòng này.".to_string()),
    }
}

impl P2pRoomState {
    pub fn with_data_root(data_root: &Path) -> Self {
        let store_path = data_root.join(P2P_ROOMS_FILE);
        let loaded = load_persisted_rooms(&store_path);
        let closed = load_closed_topics(&closed_topics_path_from_rooms_path(&store_path));
        Self {
            rooms_by_board: Arc::new(RwLock::new(loaded)),
            active_boards: Arc::new(RwLock::new(std::collections::HashSet::new())),
            closed_topics: Arc::new(RwLock::new(closed)),
            core: Arc::new(RwLock::new(None)),
            store_path: Arc::new(RwLock::new(Some(store_path))),
            persist_lock: Arc::new(Mutex::new(())),
        }
    }

    pub async fn board_role(&self, board_id: &str) -> BoardAccessRole {
        let guard = self.rooms_by_board.read().await;
        resolve_board_role(&guard, board_id)
    }

    pub async fn ensure_can_edit(&self, board_id: &str) -> Result<(), String> {
        let guard = self.rooms_by_board.read().await;
        check_board_can_edit(&guard, board_id)
    }

    pub fn ensure_can_edit_sync(&self, board_id: &str) -> Result<(), String> {
        let guard = self
            .rooms_by_board
            .try_read()
            .map_err(|_| "Trạng thái phòng P2P đang bận".to_string())?;
        check_board_can_edit(&guard, board_id)
    }

    pub async fn persist_rooms(&self) {
        let _persist_guard = self.persist_lock.lock().await;
        let Some(path) = self.store_path.read().await.clone() else {
            return;
        };
        let snapshot = self.rooms_by_board.read().await.clone();
        let closed_snapshot = self.closed_topics.read().await.clone();
        let res = tokio::task::spawn_blocking(move || {
            write_persisted_rooms(&path, &snapshot)?;
            if !closed_snapshot.is_empty() {
                write_closed_topics(&closed_topics_path_from_rooms_path(&path), &closed_snapshot)?;
            }
            Ok::<(), String>(())
        })
        .await
        .map_err(|err| err.to_string())
        .and_then(|inner| inner);
        if let Err(err) = res {
            fsd_core::utils::log_error(&format!("[p2p] không lưu được {P2P_ROOMS_FILE}: {err}"));
        }
    }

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

    /// Yêu cầu tải blob ảnh từ các peer đang trong phòng (nếu chưa có trong FsStore local).
    pub async fn ensure_board_asset(
        &self,
        board_id: &str,
        hash: &str,
        app: tauri::AppHandle,
    ) {
        let Some(core) = self.core.read().await.clone() else {
            return;
        };
        let target = {
            let guard = self.rooms_by_board.read().await;
            guard.iter().find_map(|(primary_id, entry)| {
                let matches = primary_id == board_id
                    || entry
                        .tabs
                        .as_deref()
                        .is_some_and(|tabs| tabs.iter().any(|t| t.id == board_id));
                if !matches || entry.local_role == BoardAccessRole::Kicked {
                    return None;
                }
                let mut peer_ids: Vec<String> = entry
                    .connected_peers
                    .iter()
                    .chain(entry.peers.keys())
                    .filter(|id| *id != "local" && *id != &entry.local_peer_id)
                    .cloned()
                    .collect();
                peer_ids.sort();
                peer_ids.dedup();
                let mut board_ids = vec![primary_id.clone()];
                if let Some(tabs) = &entry.tabs {
                    for tab in tabs {
                        if !board_ids.contains(&tab.id) {
                            board_ids.push(tab.id.clone());
                        }
                    }
                }
                Some((entry.topic_hex.clone(), peer_ids, board_ids))
            })
        };
        let Some((topic_hex, peer_ids, board_ids)) = target else {
            return;
        };
        let Ok(topic_id) = FSDCore::parse_topic_id_hex(&topic_hex) else {
            return;
        };
        let (tx, mut rx) = mpsc::unbounded_channel();
        match core
            .ensure_asset_from_peer_ids(&topic_id, hash, &peer_ids, tx)
            .await
        {
            Ok(true) => {
                for bid in board_ids {
                    let _ = app.emit(&format!("fsd://board/{bid}/asset-ready"), hash);
                }
            }
            Ok(false) => {
                tauri::async_runtime::spawn(async move {
                    if let Some(CoreEvent::AssetReady { hash, .. }) = rx.recv().await {
                        for bid in board_ids {
                            let _ = app.emit(&format!("fsd://board/{bid}/asset-ready"), &hash);
                        }
                    }
                });
            }
            Err(err) => {
                fsd_core::utils::log_warn(&format!("[p2p] không tải được ảnh {hash}: {err}"));
            }
        }
    }

    pub async fn remove_board_room(&self, board_id: &str) -> Option<P2pRoomEntry> {
        let (removed, still_referenced) = {
            let mut guard = self.rooms_by_board.write().await;
            let removed = guard.remove(board_id);
            let still_referenced = removed.as_ref().is_some_and(|entry| {
                let target_hex = entry.topic_hex.to_ascii_lowercase();
                guard
                    .values()
                    .any(|other| other.topic_hex.to_ascii_lowercase() == target_hex)
            });
            (removed, still_referenced)
        };
        if let Some(ref entry) = removed {
            let is_owner = entry.is_local_owner();
            if is_owner && !still_referenced {
                self.closed_topics
                    .write()
                    .await
                    .insert(entry.topic_hex.to_ascii_lowercase());
            }
            if !still_referenced {
                if let Some(core) = self.core.read().await.clone() {
                    if let Ok(topic_id) = FSDCore::parse_topic_id_hex(&entry.topic_hex) {
                        if is_owner {
                            let _ = core
                                .broadcast_room_closed(
                                    &topic_id,
                                    Some("Chủ phòng đã đóng phòng.".to_string()),
                                )
                                .await;
                        }
                        core.delete_room(&topic_id).await;
                    }
                }
            }
            self.persist_rooms().await;
        }
        removed
    }

    pub async fn prune_missing_boards(&self, app_state: &AppState) -> bool {
        let board_ids: Vec<String> = {
            let guard = self.rooms_by_board.read().await;
            guard.keys().cloned().collect()
        };
        let mut stale_board_ids = Vec::new();
        for board_id in board_ids {
            if !app_state.board_exists(&board_id).await {
                stale_board_ids.push(board_id);
            }
        }
        if stale_board_ids.is_empty() {
            return false;
        }
        let mut removed_any = false;
        let mut guard = self.rooms_by_board.write().await;
        for board_id in stale_board_ids {
            if guard.remove(&board_id).is_some() {
                removed_any = true;
            }
        }
        removed_any
    }

    pub async fn restore_persisted_rooms(&self, app: tauri::AppHandle, app_state: AppState) {
        let Some(core) = self.core.read().await.clone() else {
            return;
        };
        let my_id = core.endpoint.id().to_string();
        let mut changed_any = self.prune_missing_boards(&app_state).await;
        let saved: Vec<(String, P2pRoomEntry)> = {
            let guard = self.rooms_by_board.read().await;
            guard
                .iter()
                .map(|(board_id, entry)| (board_id.clone(), entry.clone()))
                .collect()
        };

        for (board_id, entry) in saved {
            let Ok(topic_id) = FSDCore::parse_topic_id_hex(&entry.topic_hex) else {
                eprintln!("[p2p] bỏ qua phòng lưu lỗi topic_hex ({board_id})");
                continue;
            };
            let known_peer_ids: Vec<String> = entry
                .peers
                .keys()
                .filter(|id| id.as_str() != "local" && id.as_str() != my_id.as_str())
                .cloned()
                .collect();
            let display_name = entry
                .peers
                .get("local")
                .map(|p| normalize_display_name(Some(p.display_name.clone())))
                .unwrap_or_else(|| "You".to_string());
            let (event_tx, event_rx) = mpsc::unbounded_channel();
            let initial_in_editor = self.active_boards.read().await.contains(&board_id);
            if let Err(err) = core
                .reopen_room(
                    topic_id,
                    Some(&entry.join_code),
                    &known_peer_ids,
                    local_presence(my_id.clone(), &display_name, initial_in_editor),
                    event_tx,
                )
                .await
            {
                eprintln!("[p2p] khôi phục phòng thất bại ({board_id}): {err}");
                continue;
            }
            let current_in_editor = self.active_boards.read().await.contains(&board_id);
            if current_in_editor != initial_in_editor {
                let _ = core
                    .set_presence_in_editor(&topic_id, current_in_editor, Some(&display_name))
                    .await;
            }

            // Spec 5A: Hợp nhất ops local (kể cả thay đổi offline) vào FSDCore trước khi nhận remote.
            if let Some((local_doc, dirty_offline)) =
                app_state.get_local_loro_snapshot(&board_id).await
            {
                if dirty_offline || !local_doc.get_map("nodes").is_empty() {
                    match core.merge_local_doc_into_room(&topic_id, &local_doc).await {
                        Ok(fresh_conflicts) => {
                            let mut snapshots_ok = true;
                            if dirty_offline {
                                let offline_snaps = app_state
                                    .export_room_snapshot_records_async(&board_id, None)
                                    .await;
                                if !offline_snaps.is_empty() {
                                    if let Err(err) = core
                                        .upsert_room_snapshots(&topic_id, offline_snaps, Vec::new())
                                        .await
                                    {
                                        snapshots_ok = false;
                                        fsd_core::utils::log_warn(&format!(
                                            "[p2p] đẩy snapshot offline lên phòng thất bại ({board_id}): {err}"
                                        ));
                                    }
                                }
                            }
                            if snapshots_ok {
                                app_state.mark_board_dirty_offline(&board_id, false).await;
                            }
                            if !fresh_conflicts.is_empty() {
                                let _ = app.emit(
                                    &format!("fsd://board/{board_id}/conflicts"),
                                    &fresh_conflicts,
                                );
                            }
                        }
                        Err(err) => {
                            fsd_core::utils::log_warn(&format!(
                                "[p2p] merge local doc vào room thất bại ({board_id}): {err}"
                            ));
                        }
                    }
                }
            }

            let all_roles = core.get_all_peer_roles(&topic_id).await;
            let current_meta_title = app_state
                .open_board_async(&board_id)
                .await
                .ok()
                .map(|snap| snap.meta.title);
            let doc_title = core
                .get_document_state(&topic_id)
                .await
                .and_then(|state| state.title)
                .map(|t| t.trim().to_string())
                .filter(|t| !is_placeholder_board_title(&board_id, t));
            let saved_title = entry
                .board_title
                .as_deref()
                .map(str::trim)
                .filter(|t| !is_placeholder_board_title(&board_id, t))
                .map(str::to_string);
            let meta_is_placeholder = current_meta_title
                .as_deref()
                .is_none_or(|t| is_placeholder_board_title(&board_id, t));
            let recover_guest_remote =
                !entry.use_remote_title && board_id.starts_with("p2p-") && meta_is_placeholder && saved_title.is_none();
            let effective_use_remote = entry.use_remote_title || recover_guest_remote;

            let mut title_to_store: Option<String> = None;
            let mut title_to_sync_to_room: Option<String> = None;
            if effective_use_remote {
                if let Some(preferred) = doc_title.clone().or(saved_title.clone()) {
                    if app_state
                        .rename_board_if_changed_async(&board_id, &preferred)
                        .await
                        .is_ok()
                    {
                        title_to_store = Some(preferred);
                    }
                }
            } else if meta_is_placeholder {
                if let Some(preferred) = saved_title.clone().or(doc_title.clone()) {
                    if app_state
                        .rename_board_if_changed_async(&board_id, &preferred)
                        .await
                        .is_ok()
                    {
                        title_to_store = Some(preferred.clone());
                        if doc_title.is_none() {
                            title_to_sync_to_room = Some(preferred);
                        }
                    }
                }
            } else if let Some(real_meta_title) = current_meta_title.clone() {
                if saved_title.is_none() {
                    title_to_store = Some(real_meta_title.clone());
                }
                if doc_title.is_none() {
                    title_to_sync_to_room = Some(real_meta_title);
                }
            }

            let (share_state, can_sync_title, already_migrated_snapshots) = {
                let mut guard = self.rooms_by_board.write().await;
                let Some(live) = guard.get_mut(&board_id) else {
                    continue;
                };
                if live.local_peer_id != my_id {
                    live.local_peer_id = my_id.clone();
                    changed_any = true;
                }
                if my_id != "local" && live.peers.remove(&my_id).is_some() {
                    changed_any = true;
                }
                for (peer_id, peer) in live.peers.iter_mut() {
                    if peer_id != "local"
                        && !peer.display_name.is_empty()
                        && is_raw_peer_id(&peer.display_name, peer_id)
                    {
                        peer.display_name.clear();
                        changed_any = true;
                    }
                }
                if reconcile_peer_roles(live, &all_roles) {
                    changed_any = true;
                }
                if recover_guest_remote && !live.use_remote_title {
                    live.use_remote_title = true;
                    changed_any = true;
                }
                if let Some(next_title) = title_to_store {
                    if live.board_title.as_deref() != Some(next_title.as_str()) {
                        live.board_title = Some(next_title);
                        changed_any = true;
                    }
                } else if recover_guest_remote && live.board_title.is_some() {
                    live.board_title = None;
                    changed_any = true;
                }
                if let Some(local_peer) = live.peers.get_mut("local") {
                    local_peer.online = true;
                }
                let can_edit = live.local_role == BoardAccessRole::CanEdit;
                (
                    build_share_state(&board_id, Some(live)),
                    can_edit,
                    live.snapshots_migrated,
                )
            };
            if can_sync_title {
                if let Some(title) = title_to_sync_to_room {
                    let _ = core.sync_room_title(&topic_id, &title).await;
                }
            }
            if let Some(doc_state) = core.get_document_state(&topic_id).await {
                let secondary_tab_ids: Vec<String> = doc_state
                    .tabs
                    .iter()
                    .filter(|tab| tab.id != board_id)
                    .map(|tab| tab.id.clone())
                    .collect();
                let mut should_reconcile = doc_state.snapshots_synced;
                if !already_migrated_snapshots {
                    let mut migration_ok = true;
                    if can_sync_title {
                        let to_migrate = collect_room_snapshot_records(
                            &app_state,
                            &board_id,
                            &secondary_tab_ids,
                        )
                        .await;
                        if !to_migrate.is_empty() {
                            match core
                                .upsert_room_snapshots(&topic_id, to_migrate, Vec::new())
                                .await
                            {
                                Ok(()) => {
                                    should_reconcile = true;
                                }
                                Err(err) => {
                                    migration_ok = false;
                                    fsd_core::utils::log_warn(&format!(
                                        "[p2p] migrate snapshot cũ lên phòng thất bại ({board_id}): {err}"
                                    ));
                                }
                            }
                        }
                    }
                    if migration_ok {
                        let mut guard = self.rooms_by_board.write().await;
                        if let Some(live) = guard.get_mut(&board_id) {
                            live.snapshots_migrated = true;
                            changed_any = true;
                        }
                    }
                }
                if should_reconcile {
                    if let Some(fresh_state) = core.get_document_state(&topic_id).await {
                        let fresh_tabs: Vec<String> = fresh_state
                            .tabs
                            .iter()
                            .filter(|tab| tab.id != board_id)
                            .map(|tab| tab.id.clone())
                            .collect();
                        reconcile_room_snapshots_to_local(
                            &app,
                            &app_state,
                            &board_id,
                            &fresh_tabs,
                            &fresh_state.snapshot_records,
                        )
                        .await;
                    }
                }
            }
            let _ = app.emit(&format!("fsd://board/{board_id}/peers"), &share_state);
            spawn_core_event_forwarder(app.clone(), self.clone(), app_state.clone(), event_rx);
        }

        let keep_topic_hexes: std::collections::HashSet<String> = {
            let guard = self.rooms_by_board.read().await;
            guard
                .values()
                .map(|entry| entry.topic_hex.to_ascii_lowercase())
                .collect()
        };
        let pruned = core.prune_orphan_room_snapshots(&keep_topic_hexes).await;
        if pruned > 0 {
            println!("[p2p] đã dọn {pruned} snapshot phòng mồ côi trong p2p/rooms");
        }

        if changed_any {
            self.persist_rooms().await;
        }
    }
}

fn is_placeholder_board_title(board_id: &str, raw_title: &str) -> bool {
    let trimmed = raw_title.trim();
    let title = trimmed
        .strip_suffix(".fsd")
        .or_else(|| trimmed.strip_suffix(".FSD"))
        .unwrap_or(trimmed)
        .trim();
    if title.is_empty() || title == board_id || title == format!("Board {board_id}") {
        return true;
    }
    if let Some(suffix) = board_id.strip_prefix("p2p-") {
        if title == format!("room-{suffix}") {
            return true;
        }
    }
    false
}

// Giữ đúng trạng thái quyền ở ranh giới IPC: chỉ Owner/Editor được ghi, Kicked bị tách riêng khỏi CanView.
pub fn map_room_role_to_access(role: RoomRole) -> BoardAccessRole {
    match role {
        RoomRole::Owner | RoomRole::Editor => BoardAccessRole::CanEdit,
        RoomRole::ReadOnly => BoardAccessRole::CanView,
        RoomRole::Kicked => BoardAccessRole::Kicked,
    }
}

pub fn map_access_to_room_role(role: BoardAccessRole) -> RoomRole {
    match role {
        BoardAccessRole::CanEdit => RoomRole::Editor,
        BoardAccessRole::CanView => RoomRole::ReadOnly,
        BoardAccessRole::Kicked => RoomRole::Kicked,
    }
}

fn normalize_display_name(display_name: Option<String>) -> String {
    display_name
        .map(|s| {
            s.trim()
                .chars()
                .take(MAX_PEER_DISPLAY_NAME_CHARS)
                .collect::<String>()
        })
        .filter(|s| !s.is_empty() && !is_hex_endpoint_id(s))
        .unwrap_or_else(|| "You".to_string())
}

fn normalize_tabs(board_id: &str, raw: Vec<RoomTabMeta>) -> Vec<RoomTabMeta> {
    let mut seen = std::collections::HashSet::new();
    let mut cleaned = Vec::new();
    for tab in raw {
        let id = tab.id.trim().to_string();
        if id.is_empty() || !seen.insert(id.clone()) {
            continue;
        }
        let title = tab.title.trim().to_string();
        cleaned.push(RoomTabMeta {
            id,
            title: if title.is_empty() {
                "Trang".to_string()
            } else {
                title
            },
            order: tab.order,
        });
    }
    if !cleaned.iter().any(|t| t.id == board_id) {
        cleaned.insert(
            0,
            RoomTabMeta {
                id: board_id.to_string(),
                title: "Trang 1".to_string(),
                order: 0,
            },
        );
    }
    cleaned.sort_by(|a, b| a.order.cmp(&b.order).then_with(|| a.id.cmp(&b.id)));
    for (idx, tab) in cleaned.iter_mut().enumerate() {
        tab.order = idx as u32;
    }
    cleaned
}

fn resolve_delta_route(
    rooms: &HashMap<String, P2pRoomEntry>,
    canvas_id: &str,
) -> Option<(String, Option<String>)> {
    if let Some(entry) = rooms.get(canvas_id) {
        return Some((entry.topic_hex.clone(), None));
    }
    for (root_id, entry) in rooms {
        if root_id == canvas_id {
            return Some((entry.topic_hex.clone(), None));
        }
        if entry
            .tabs
            .as_deref()
            .is_some_and(|tabs| tabs.iter().any(|t| t.id == canvas_id))
        {
            return Some((entry.topic_hex.clone(), Some(canvas_id.to_string())));
        }
    }
    None
}

fn local_presence(peer_id: String, display_name: &str, in_editor: bool) -> PeerPresence {
    PeerPresence {
        peer_id,
        display_name: display_name.to_string(),
        color: "#18181b".to_string(),
        in_editor,
    }
}

fn apply_role_changed(entry: &mut P2pRoomEntry, peer_id: &str, access: BoardAccessRole) {
    if let Some(peer) = entry.peers.get_mut(peer_id) {
        peer.role = access;
        if access == BoardAccessRole::Kicked {
            peer.online = false;
        }
    }
    if peer_id == "local" || (!entry.local_peer_id.is_empty() && peer_id == entry.local_peer_id) {
        entry.local_role = access;
        if access == BoardAccessRole::Kicked {
            entry.connected_peers.clear();
            for peer in entry.peers.values_mut() {
                peer.online = false;
            }
        }
        if let Some(local_peer) = entry.peers.get_mut("local") {
            local_peer.role = access;
            if access == BoardAccessRole::Kicked {
                local_peer.online = false;
            }
        }
    }
}

fn reconcile_peer_roles(entry: &mut P2pRoomEntry, roles: &HashMap<String, RoomRole>) -> bool {
    if roles.is_empty() {
        return false;
    }
    let mut changed = false;
    let next_owner = roles
        .iter()
        .find_map(|(peer_id, role)| (*role == RoomRole::Owner).then(|| peer_id.clone()));
    if let Some(owner_id) = next_owner {
        if entry.owner_peer_id.as_deref() != Some(owner_id.as_str()) {
            entry.owner_peer_id = Some(owner_id);
            changed = true;
        }
    }
    if !entry.local_peer_id.is_empty() {
        let local_access = roles
            .get(&entry.local_peer_id)
            .copied()
            .map(map_room_role_to_access)
            .unwrap_or(BoardAccessRole::CanView);
        if entry.local_role != local_access {
            entry.local_role = local_access;
            changed = true;
        }
        if let Some(local_peer) = entry.peers.get_mut("local") {
            if local_peer.role != local_access {
                local_peer.role = local_access;
                changed = true;
            }
            if local_access == BoardAccessRole::Kicked && local_peer.online {
                local_peer.online = false;
                changed = true;
            }
        }
    }
    for (peer_id, peer) in entry.peers.iter_mut() {
        if peer_id == "local" {
            continue;
        }
        if let Some(role) = roles.get(peer_id).copied() {
            let access = map_room_role_to_access(role);
            if peer.role != access {
                peer.role = access;
                changed = true;
            }
            if access == BoardAccessRole::Kicked && peer.online {
                peer.online = false;
                changed = true;
            }
        }
    }
    changed
}

/// Applies a remote `PeerPresence` into `entry` and returns `true` when persisted room metadata changed.
fn apply_presence_update(
    entry: &mut P2pRoomEntry,
    presence: &PeerPresence,
    role_from_doc: BoardAccessRole,
) -> bool {
    if entry.local_role == BoardAccessRole::Kicked {
        return false;
    }
    if presence.peer_id == "local" || presence.peer_id.trim().is_empty() {
        return false;
    }
    if !entry.local_peer_id.is_empty() && presence.peer_id == entry.local_peer_id {
        return false;
    }
    entry.connected_peers.insert(presence.peer_id.clone());

    let clean_name: String = presence
        .display_name
        .trim()
        .chars()
        .take(MAX_PEER_DISPLAY_NAME_CHARS)
        .collect();
    let incoming_is_raw = is_raw_peer_id(&clean_name, &presence.peer_id);

    if let Some(peer_entry) = entry.peers.get_mut(&presence.peer_id) {
        peer_entry.online = presence.in_editor;
        if incoming_is_raw {
            return false;
        }
        let existing_is_named = !is_raw_peer_id(&peer_entry.display_name, &presence.peer_id)
            && !is_generic_peer_name(&peer_entry.display_name);
        if existing_is_named && is_generic_peer_name(&clean_name) {
            return false;
        }
        if peer_entry.display_name != clean_name {
            peer_entry.display_name = clean_name;
            return true;
        }
        return false;
    }

    if incoming_is_raw || entry.peers.len() >= MAX_TRACKED_REMOTE_PEERS {
        return false;
    }
    entry.peers.insert(
        presence.peer_id.clone(),
        RoomPeerPresence {
            peer_id: presence.peer_id.clone(),
            display_name: clean_name,
            role: role_from_doc,
            online: presence.in_editor,
            is_owner: false,
        },
    );
    true
}

fn build_closed_share_state(board_id: &str) -> RoomShareState {
    RoomShareState {
        join_code: format!("fsd-room:{board_id}"),
        role: BoardAccessRole::Kicked,
        peers: Vec::new(),
        is_shared: false,
        is_owner: false,
        board_title: None,
        tabs: None,
        connected_peer_count: 0,
    }
}

fn build_share_state(board_id: &str, entry: Option<&P2pRoomEntry>) -> RoomShareState {
    match entry {
        Some(room) => {
            let local_is_owner = room.is_local_owner();
            let mut peers: Vec<RoomPeerPresence> = room
                .peers
                .values()
                .filter(|peer| {
                    peer.peer_id == "local"
                        || room.local_peer_id.is_empty()
                        || peer.peer_id != room.local_peer_id
                })
                .cloned()
                .filter_map(|mut peer| {
                    peer.is_owner = if peer.peer_id == "local" {
                        local_is_owner
                    } else {
                        room.owner_peer_id
                            .as_deref()
                            .is_some_and(|owner_id| owner_id == peer.peer_id)
                    };
                    if peer.peer_id == "local" {
                        if is_hex_endpoint_id(&peer.display_name) {
                            peer.display_name = "You".to_string();
                        }
                        return Some(peer);
                    }
                    if is_raw_peer_id(&peer.display_name, &peer.peer_id) {
                        peer.display_name.clear();
                    }
                    let is_ghost = peer.display_name.is_empty()
                        && !peer.online
                        && !peer.is_owner
                        && peer.role == BoardAccessRole::CanView
                        && !room.connected_peers.contains(&peer.peer_id);
                    (!is_ghost).then_some(peer)
                })
                .collect();
            peers.sort_by(|a, b| a.peer_id.cmp(&b.peer_id));
            RoomShareState {
                join_code: room.join_code.clone(),
                role: room.local_role,
                peers,
                is_shared: true,
                is_owner: local_is_owner,
                board_title: if room.use_remote_title {
                    room.board_title.clone()
                } else {
                    None
                },
                tabs: room.tabs.clone(),
                connected_peer_count: room.connected_peers.len(),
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
                is_owner: true,
            }],
            is_shared: false,
            is_owner: true,
            board_title: None,
            tabs: None,
            connected_peer_count: 0,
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

async fn collect_room_snapshot_records(
    app_state: &AppState,
    board_id: &str,
    secondary_tab_ids: &[String],
) -> Vec<RoomSnapshotRecord> {
    let mut records = app_state
        .export_room_snapshot_records_async(board_id, None)
        .await;
    for tab_id in secondary_tab_ids {
        if tab_id != board_id {
            records.extend(
                app_state
                    .export_room_snapshot_records_async(tab_id, Some(tab_id.clone()))
                    .await,
            );
        }
    }
    records
}

async fn reconcile_room_snapshots_to_local(
    app: &tauri::AppHandle,
    app_state: &AppState,
    board_id: &str,
    secondary_tab_ids: &[String],
    all_records: &[RoomSnapshotRecord],
) {
    let primary_snaps: Vec<RoomSnapshotRecord> = all_records
        .iter()
        .filter(|s| s.tab_id.is_none())
        .cloned()
        .collect();
    match app_state
        .apply_remote_snapshots_async(board_id, primary_snaps)
        .await
    {
        Ok(Some(summaries)) => {
            let _ = app.emit(&format!("fsd://board/{board_id}/snapshots"), &summaries);
        }
        Ok(None) => {}
        Err(err) => {
            fsd_core::utils::log_error(&format!(
                "[p2p] đồng bộ snapshot từ peer thất bại ({board_id}): {err}"
            ));
        }
    }
    for tab_id in secondary_tab_ids {
        if tab_id == board_id {
            continue;
        }
        let tab_snaps: Vec<RoomSnapshotRecord> = all_records
            .iter()
            .filter(|s| s.tab_id.as_deref() == Some(tab_id.as_str()))
            .cloned()
            .collect();
        match app_state
            .apply_remote_snapshots_async(tab_id, tab_snaps)
            .await
        {
            Ok(Some(summaries)) => {
                let _ = app.emit(&format!("fsd://board/{tab_id}/snapshots"), &summaries);
            }
            Ok(None) => {}
            Err(err) => {
                fsd_core::utils::log_error(&format!(
                    "[p2p] đồng bộ snapshot tab từ peer thất bại ({tab_id}): {err}"
                ));
            }
        }
    }
}

async fn apply_remote_delta_snapshot(
    app: &tauri::AppHandle,
    room_state: &P2pRoomState,
    app_state: &AppState,
    topic_hex: &str,
) {
    let Ok(topic_id) = FSDCore::parse_topic_id_hex(topic_hex) else {
        return;
    };
    let (room_doc, all_roles) = match room_state.core.read().await.clone() {
        Some(core) => (
            core.get_document_state(&topic_id).await,
            core.get_all_peer_roles(&topic_id).await,
        ),
        None => (None, HashMap::new()),
    };
    let (
        remote_title,
        primary_tab_title,
        primary_tab_order,
        remote_doc,
        remote_tabs,
        remote_snapshot_records,
        remote_snapshots_synced,
    ) = match room_doc {
        Some(state) => {
            let doc = match serde_json::from_value::<BoardDocument>(state.document) {
                Ok(parsed) => Some(parsed),
                Err(err) => {
                    fsd_core::utils::log_error(&format!(
                        "[p2p] giải mã BoardDocument từ peer thất bại: {err}"
                    ));
                    None
                }
            };
            (
                state.title,
                state.primary_tab_title,
                state.primary_tab_order,
                doc,
                state.tabs,
                state.snapshot_records,
                state.snapshots_synced,
            )
        }
        None => (None, None, None, None, Vec::new(), Vec::new(), false),
    };
    let boards: Vec<_> = {
        let guard = room_state.rooms_by_board.read().await;
        guard
            .iter()
            .filter(|(_, e)| e.topic_hex == topic_hex && e.local_role != BoardAccessRole::Kicked)
            .map(|(board_id, e)| {
                (
                    board_id.clone(),
                    e.use_remote_title,
                    e.board_title.clone(),
                    e.tabs.clone(),
                )
            })
            .collect()
    };
    for (board_id, use_remote_title, prev_title, prev_tabs) in boards {
        let mut next_title_to_store: Option<String> = None;
        if use_remote_title {
            if let Some(ref next_title) = remote_title {
                if !is_placeholder_board_title(&board_id, next_title) {
                    if let Ok(Some(meta)) = app_state
                        .rename_board_if_changed_async(&board_id, next_title)
                        .await
                    {
                        if prev_title.as_deref() != Some(meta.title.as_str()) {
                            next_title_to_store = Some(meta.title);
                        }
                    } else if prev_title.as_deref() != Some(next_title.as_str()) {
                        next_title_to_store = Some(next_title.clone());
                    }
                }
            }
        }

        if let Some(doc) = remote_doc.clone() {
            match app_state.apply_remote_document(&board_id, doc).await {
                Ok(Some(delta)) => {
                    let _ = app.emit(&format!("fsd://board/{board_id}/delta"), &delta);
                }
                Ok(None) => {}
                Err(err) => {
                    fsd_core::utils::log_error(&format!(
                        "[p2p] cập nhật board từ peer thất bại ({board_id}): {err}"
                    ));
                }
            }
        }

        let mut mapped_tabs = Vec::with_capacity(remote_tabs.len() + 1);
        mapped_tabs.push(RoomTabMeta {
            id: board_id.clone(),
            title: primary_tab_title
                .clone()
                .unwrap_or_else(|| "Trang 1".to_string()),
            order: primary_tab_order.unwrap_or(0),
        });
        let mut secondary_tab_ids = Vec::with_capacity(remote_tabs.len());
        for tab in &remote_tabs {
            if tab.id == board_id {
                continue;
            }
            secondary_tab_ids.push(tab.id.clone());
            mapped_tabs.push(RoomTabMeta {
                id: tab.id.clone(),
                title: tab.title.clone(),
                order: tab.order,
            });
            let mut parsed_nodes = Vec::with_capacity(tab.nodes.len());
            for raw_node in &tab.nodes {
                match serde_json::from_value::<ShapeNode>(raw_node.clone()) {
                    Ok(node) => parsed_nodes.push(node),
                    Err(err) => {
                        fsd_core::utils::log_error(&format!(
                            "[p2p] giải mã node tab thất bại ({}): {err}",
                            tab.id
                        ));
                    }
                }
            }
            let tab_doc = BoardDocument {
                nodes: parsed_nodes,
                snapshots: Vec::new(),
                tabs: None,
                active_tab_id: None,
            };
            match app_state.apply_remote_document(&tab.id, tab_doc).await {
                Ok(Some(tab_delta)) => {
                    let _ = app.emit(&format!("fsd://board/{}/delta", tab.id), &tab_delta);
                }
                Ok(None) => {}
                Err(err) => {
                    fsd_core::utils::log_error(&format!(
                        "[p2p] cập nhật tab từ peer thất bại ({}): {err}",
                        tab.id
                    ));
                }
            }
            if !tab.title.trim().is_empty() {
                let _ = app_state
                    .rename_board_if_changed_async(&tab.id, &tab.title)
                    .await;
            }
        }

        if remote_snapshots_synced {
            reconcile_room_snapshots_to_local(
                app,
                app_state,
                &board_id,
                &secondary_tab_ids,
                &remote_snapshot_records,
            )
            .await;
        }

        let normalized_tabs = normalize_tabs(&board_id, mapped_tabs);
        let tabs_changed = prev_tabs.as_deref() != Some(normalized_tabs.as_slice());
        let (share_state, should_persist) = {
            let mut guard = room_state.rooms_by_board.write().await;
            if let Some(entry) = guard.get_mut(&board_id) {
                let mut mutated = false;
                if let Some(title) = next_title_to_store {
                    entry.board_title = Some(title);
                    mutated = true;
                }
                if tabs_changed {
                    entry.tabs = Some(normalized_tabs);
                    mutated = true;
                }
                if reconcile_peer_roles(entry, &all_roles) {
                    mutated = true;
                }
                if mutated {
                    (Some(build_share_state(&board_id, Some(entry))), true)
                } else {
                    (None, false)
                }
            } else {
                (None, false)
            }
        };
        if should_persist {
            room_state.persist_rooms().await;
        }
        if let Some(state) = share_state {
            let _ = app.emit(&format!("fsd://board/{board_id}/peers"), &state);
        }
    }
}

pub const DEFAULT_AI_CURSOR_NAME: &str = "AI Assistant";
const MAX_AI_CURSOR_NAME_CHARS: usize = 40;

pub(crate) fn sanitize_ai_cursor_name(raw: Option<&str>) -> String {
    let trimmed = raw.map(str::trim).unwrap_or("");
    if trimmed.is_empty() {
        return DEFAULT_AI_CURSOR_NAME.to_string();
    }
    trimmed.chars().take(MAX_AI_CURSOR_NAME_CHARS).collect()
}

fn build_cursor_ephemeral_payload(
    cursor: &fsd_core::core::CursorUpdate,
    owner_name: &str,
) -> serde_json::Value {
    let is_ai = cursor.is_ai == Some(true);
    let peer_id = if is_ai {
        format!("{}:ai", cursor.peer_id)
    } else {
        cursor.peer_id.clone()
    };
    let peer_name = if is_ai {
        let label = sanitize_ai_cursor_name(cursor.peer_name.as_deref());
        let owner = owner_name.trim();
        if owner.is_empty() {
            label
        } else {
            format!("{label} · {owner}")
        }
    } else {
        owner_name.to_string()
    };
    serde_json::json!({
        "peerId": peer_id,
        "peerName": peer_name,
        "cursor": { "x": cursor.x, "y": cursor.y },
        "selectedIds": cursor.selected_ids,
        "draggingGhost": null,
        "sheetId": cursor.sheet_id,
    })
}

/// Broadcasts an AI cursor position to teammates in the board's P2P room (requires Can edit).
pub async fn broadcast_ai_cursor(
    room_state: P2pRoomState,
    board_id: &str,
    x: f64,
    y: f64,
    sheet_id: Option<String>,
    peer_name: Option<String>,
) {
    if room_state.ensure_can_edit(board_id).await.is_err() {
        return;
    }
    let route = {
        let guard = room_state.rooms_by_board.read().await;
        resolve_delta_route(&guard, board_id)
    };
    let Some((topic_hex, _)) = route else {
        return;
    };
    let Some(core) = room_state.core.read().await.clone() else {
        return;
    };
    let Ok(topic_id) = FSDCore::parse_topic_id_hex(&topic_hex) else {
        return;
    };
    let label = sanitize_ai_cursor_name(peer_name.as_deref());
    let _ = core
        .update_cursor_for_ai(&topic_id, x, y, sheet_id, Some(label))
        .await;
}

// Chuyển CoreEvent từ FSDCore sang kênh event Tauri qua topic_hex để tránh kéo iroh_gossip vào src-tauri.
pub fn spawn_core_event_forwarder(
    app: tauri::AppHandle,
    room_state: P2pRoomState,
    app_state: AppState,
    mut event_rx: mpsc::UnboundedReceiver<CoreEvent>,
) {
    let pending_topics = Arc::new(std::sync::Mutex::new(std::collections::HashSet::<String>::new()));
    let delta_notify = Arc::new(tokio::sync::Notify::new());
    {
        let app = app.clone();
        let room_state = room_state.clone();
        let app_state = app_state.clone();
        let pending_topics = pending_topics.clone();
        let delta_notify = delta_notify.clone();
        tauri::async_runtime::spawn(async move {
            loop {
                delta_notify.notified().await;
                // Gom các gói SyncRes/Delta đến sát nhau trong ~1 frame để tránh parse & emit lặp liên tiếp
                tokio::time::sleep(std::time::Duration::from_millis(16)).await;
                loop {
                    let topics: Vec<String> = {
                        let mut guard = pending_topics.lock().unwrap_or_else(|e| e.into_inner());
                        guard.drain().collect()
                    };
                    if topics.is_empty() {
                        break;
                    }
                    for hex in topics {
                        apply_remote_delta_snapshot(&app, &room_state, &app_state, &hex).await;
                    }
                }
            }
        });
    }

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
                                    && e.local_role != BoardAccessRole::Kicked
                                    && (e.local_peer_id.is_empty()
                                        || e.local_peer_id != cursor.peer_id)
                            })
                            .map(|(board_id, e)| {
                                let name = e
                                    .peers
                                    .get(&cursor.peer_id)
                                    .map(|p| p.display_name.trim().to_string())
                                    .filter(|n| !is_raw_peer_id(n, &cursor.peer_id))
                                    .unwrap_or_default();
                                (board_id.clone(), name)
                            })
                            .collect()
                    };
                    for (board_id, owner_name) in targets {
                        let payload = build_cursor_ephemeral_payload(cursor, &owner_name);
                        let _ = app.emit(&format!("fsd://board/{board_id}/ephemeral"), &payload);
                    }
                }
                CoreEvent::DeltaApplied { topic_id, .. } => {
                    let hex = FSDCore::topic_id_to_hex(topic_id);
                    {
                        let mut guard = pending_topics.lock().unwrap_or_else(|e| e.into_inner());
                        guard.insert(hex);
                    }
                    delta_notify.notify_one();
                }
                CoreEvent::PresenceUpdated { topic_id, presence } => {
                    let hex = FSDCore::topic_id_to_hex(topic_id);
                    if presence.peer_id == "local" || presence.peer_id.trim().is_empty() {
                        continue;
                    }
                    let role_from_doc = match room_state.core.read().await.clone() {
                        Some(core) => {
                            map_room_role_to_access(core.get_peer_role(topic_id, &presence.peer_id).await)
                        }
                        None => BoardAccessRole::CanView,
                    };
                    let mut should_persist = false;
                    emit_peer_updates(&app, &room_state, &hex, |entry| {
                        if apply_presence_update(entry, presence, role_from_doc) {
                            should_persist = true;
                        }
                    })
                    .await;
                    if should_persist {
                        room_state.persist_rooms().await;
                    }
                }
                CoreEvent::PeerJoined { topic_id, peer_id } => {
                    let hex = FSDCore::topic_id_to_hex(topic_id);
                    let id = peer_id.to_string();
                    emit_peer_updates(&app, &room_state, &hex, |entry| {
                        if entry.local_role == BoardAccessRole::Kicked {
                            return;
                        }
                        if !entry.local_peer_id.is_empty() && id == entry.local_peer_id {
                            return;
                        }
                        // Chỉ ghi nhận trạng thái kết nối P2P ở đây; chờ gói Presence hợp lệ
                        // (đến ngay sau ~200ms) để thêm tên thành viên thay vì chèn mã peer thô.
                        entry.connected_peers.insert(id.clone());
                    })
                    .await;
                    // Nếu còn chỉnh sửa offline chưa đẩy lên phòng (do lỗi trước đó hoặc lúc khởi động),
                    // hợp nhất ngay khi có peer kết nối lại để gỡ khóa apply_remote_document và bật Diff View nếu có conflict.
                    if let Some(core) = room_state.core.read().await.clone() {
                        let dirty_boards: Vec<String> = {
                            let guard = room_state.rooms_by_board.read().await;
                            guard
                                .iter()
                                .filter(|(_, e)| {
                                    e.topic_hex == hex
                                        && e.local_role != BoardAccessRole::Kicked
                                })
                                .map(|(board_id, _)| board_id.clone())
                                .collect()
                        };
                        let mut merged_any = false;
                        for board_id in dirty_boards {
                            if let Some((local_doc, true)) =
                                app_state.get_local_loro_snapshot(&board_id).await
                            {
                                match core.merge_local_doc_into_room(topic_id, &local_doc).await {
                                    Ok(fresh_conflicts) => {
                                        let mut snapshots_ok = true;
                                        let offline_snaps = app_state
                                            .export_room_snapshot_records_async(&board_id, None)
                                            .await;
                                        if !offline_snaps.is_empty() {
                                            if let Err(err) = core
                                                .upsert_room_snapshots(
                                                    topic_id,
                                                    offline_snaps,
                                                    Vec::new(),
                                                )
                                                .await
                                            {
                                                snapshots_ok = false;
                                                fsd_core::utils::log_warn(&format!(
                                                    "[p2p] đẩy snapshot offline khi peer reconnect thất bại ({board_id}): {err}"
                                                ));
                                            }
                                        }
                                        if snapshots_ok {
                                            app_state
                                                .mark_board_dirty_offline(&board_id, false)
                                                .await;
                                        }
                                        merged_any = true;
                                        if !fresh_conflicts.is_empty() {
                                            let _ = app.emit(
                                                &format!("fsd://board/{board_id}/conflicts"),
                                                &fresh_conflicts,
                                            );
                                        }
                                    }
                                    Err(err) => {
                                        fsd_core::utils::log_warn(&format!(
                                            "[p2p] merge local doc khi peer reconnect thất bại ({board_id}): {err}"
                                        ));
                                    }
                                }
                            }
                        }
                        if merged_any {
                            let mut guard = pending_topics.lock().unwrap_or_else(|e| e.into_inner());
                            guard.insert(hex);
                            drop(guard);
                            delta_notify.notify_one();
                        }
                    }
                }
                CoreEvent::PeerLeft { topic_id, peer_id } => {
                    let hex = FSDCore::topic_id_to_hex(topic_id);
                    emit_peer_updates(&app, &room_state, &hex, |entry| {
                        let id = peer_id.to_string();
                        entry.connected_peers.remove(&id);
                        if let Some(peer) = entry.peers.get_mut(&id) {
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
                    room_state.persist_rooms().await;
                }
                CoreEvent::SyncError { message, .. } => {
                    fsd_core::utils::log_error(&format!("[p2p] sync error: {message}"));
                }
                CoreEvent::ConflictsDetected {
                    topic_id,
                    conflicts,
                } => {
                    let hex = FSDCore::topic_id_to_hex(topic_id);
                    let target_boards: Vec<String> = {
                        let guard = room_state.rooms_by_board.read().await;
                        guard
                            .iter()
                            .filter(|(_, e)| {
                                e.topic_hex == hex && e.local_role != BoardAccessRole::Kicked
                            })
                            .map(|(board_id, _)| board_id.clone())
                            .collect()
                    };
                    for board_id in target_boards {
                        let _ = app.emit(&format!("fsd://board/{board_id}/conflicts"), conflicts);
                    }
                }
                CoreEvent::ConflictsResolved {
                    topic_id,
                    remaining,
                    resolved_count,
                    resolved_by,
                    resolver_name,
                    concurrent,
                } => {
                    let hex = FSDCore::topic_id_to_hex(topic_id);
                    let my_id = room_state
                        .core
                        .read()
                        .await
                        .as_ref()
                        .map(|c| c.endpoint.id().to_string())
                        .unwrap_or_default();
                    let resolved_by_is_local =
                        !resolved_by.is_empty() && resolved_by.as_str() == my_id.as_str();
                    let target_boards: Vec<(String, String)> = {
                        let guard = room_state.rooms_by_board.read().await;
                        guard
                            .iter()
                            .filter(|(_, e)| {
                                e.topic_hex == hex && e.local_role != BoardAccessRole::Kicked
                            })
                            .map(|(board_id, entry)| {
                                let name = if !is_raw_peer_id(resolver_name, resolved_by)
                                    && !is_generic_peer_name(resolver_name)
                                {
                                    resolver_name.clone()
                                } else if resolved_by_is_local {
                                    entry
                                        .peers
                                        .get("local")
                                        .map(|p| p.display_name.clone())
                                        .filter(|n| !is_hex_endpoint_id(n))
                                        .unwrap_or_else(|| "You".to_string())
                                } else {
                                    entry
                                        .peers
                                        .get(resolved_by)
                                        .map(|p| p.display_name.clone())
                                        .filter(|n| !is_raw_peer_id(n, resolved_by))
                                        .unwrap_or_else(|| "Peer".to_string())
                                };
                                (board_id.clone(), name)
                            })
                            .collect()
                    };
                    for (board_id, display_name) in target_boards {
                        let _ = app.emit(&format!("fsd://board/{board_id}/conflicts"), remaining);
                        let payload = MergeConflictsResolvedPayload {
                            resolved_count: *resolved_count,
                            resolved_by: resolved_by.clone(),
                            resolver_name: display_name,
                            resolved_by_is_local,
                            concurrent: *concurrent,
                        };
                        let _ = app.emit(
                            &format!("fsd://board/{board_id}/conflicts-resolved"),
                            &payload,
                        );
                    }
                }
                CoreEvent::RoomRecovered {
                    topic_id,
                    source,
                    wal_frames_replayed,
                    wal_truncated,
                    quarantined_files,
                } => {
                    let hex = FSDCore::topic_id_to_hex(topic_id);
                    let target_boards: Vec<String> = {
                        let guard = room_state.rooms_by_board.read().await;
                        guard
                            .iter()
                            .filter(|(_, e)| e.topic_hex == hex)
                            .map(|(board_id, _)| board_id.clone())
                            .collect()
                    };
                    let mut recorded_any = false;
                    for board_id in target_boards {
                        if source == "backup" {
                            app_state.record_warning(StorageWarning {
                                board_id: board_id.clone(),
                                kind: StorageWarningKind::RecoveredFromBackup,
                                message: "Phòng cộng tác đã được khôi phục từ bản dự phòng (.bak).".to_string(),
                                detail: None,
                            });
                            recorded_any = true;
                        }
                        if *wal_frames_replayed > 0 {
                            fsd_core::utils::log_info(&format!(
                                "[recovery] phòng '{board_id}' ({hex}): đã khôi phục {wal_frames_replayed} frame hợp lệ từ WAL"
                            ));
                        }
                        if *wal_truncated {
                            app_state.record_warning(StorageWarning {
                                board_id: board_id.clone(),
                                kind: StorageWarningKind::WalTruncated,
                                message: "Phần cuối nhật ký WAL của phòng bị cắt do tắt đột ngột.".to_string(),
                                detail: None,
                            });
                            recorded_any = true;
                        }
                        if !quarantined_files.is_empty() {
                            app_state.record_warning(StorageWarning {
                                board_id,
                                kind: StorageWarningKind::CorruptQuarantined,
                                message: "Đã cách ly tệp phòng bị hỏng để bảo vệ dữ liệu.".to_string(),
                                detail: Some(quarantined_files.join(", ")),
                            });
                            recorded_any = true;
                        }
                    }
                    if recorded_any {
                        let _ = app.emit(
                            "fsd://storage-warnings",
                            &app_state.get_storage_warnings(),
                        );
                    }
                }
                CoreEvent::RoomClosed { topic_id, .. } => {
                    let hex = FSDCore::topic_id_to_hex(topic_id);
                    let closed_boards =
                        handle_room_closed_topic(&room_state, &app_state, &hex).await;
                    for board_id in closed_boards {
                        let state = build_closed_share_state(&board_id);
                        let _ = app.emit(&format!("fsd://board/{board_id}/peers"), &state);
                    }
                }
                CoreEvent::AssetReady { topic_id, hash } => {
                    let hex = FSDCore::topic_id_to_hex(topic_id);
                    let board_ids: Vec<String> = {
                        let guard = room_state.rooms_by_board.read().await;
                        let mut ids = Vec::new();
                        for (board_id, entry) in guard.iter() {
                            if entry.topic_hex != hex || entry.local_role == BoardAccessRole::Kicked
                            {
                                continue;
                            }
                            if !ids.contains(board_id) {
                                ids.push(board_id.clone());
                            }
                            if let Some(tabs) = &entry.tabs {
                                for tab in tabs {
                                    if !ids.contains(&tab.id) {
                                        ids.push(tab.id.clone());
                                    }
                                }
                            }
                        }
                        ids
                    };
                    for board_id in board_ids {
                        let _ = app.emit(&format!("fsd://board/{board_id}/asset-ready"), hash);
                    }
                }
                _ => {}
            }
        }
    });
}

async fn handle_room_closed_topic(
    room_state: &P2pRoomState,
    app_state: &AppState,
    topic_hex: &str,
) -> Vec<String> {
    let hex = topic_hex.to_ascii_lowercase();
    room_state.closed_topics.write().await.insert(hex.clone());
    let (closed_boards, child_tab_ids, owner_still_present) = {
        let mut guard = room_state.rooms_by_board.write().await;
        let ids: Vec<String> = guard
            .iter()
            .filter(|(_, e)| e.topic_hex.eq_ignore_ascii_case(&hex) && !e.is_local_owner())
            .map(|(board_id, _)| board_id.clone())
            .collect();
        let mut tab_ids = HashSet::new();
        for board_id in &ids {
            if let Some(removed) = guard.remove(board_id) {
                if let Some(tabs) = removed.tabs {
                    for tab in tabs {
                        if tab.id != *board_id && !tab.id.trim().is_empty() {
                            tab_ids.insert(tab.id);
                        }
                    }
                }
            }
        }
        let owner_exists = guard
            .values()
            .any(|e| e.topic_hex.eq_ignore_ascii_case(&hex) && e.is_local_owner());
        (ids, tab_ids, owner_exists)
    };
    if !closed_boards.is_empty() {
        {
            let mut active = room_state.active_boards.write().await;
            for board_id in closed_boards.iter().chain(child_tab_ids.iter()) {
                active.remove(board_id);
            }
        }
        if !owner_still_present {
            if let Some(core) = room_state.core.read().await.clone() {
                if let Ok(topic_id) = FSDCore::parse_topic_id_hex(&hex) {
                    core.delete_room(&topic_id).await;
                }
            }
        }
        for board_id in closed_boards.iter().chain(child_tab_ids.iter()) {
            if let Err(err) = app_state.delete_board_async(board_id).await {
                fsd_core::utils::log_warn(&format!(
                    "[p2p] không xóa được bản cục bộ '{board_id}' sau khi phòng đóng: {err}"
                ));
            }
        }
    }
    room_state.persist_rooms().await;
    closed_boards
}

pub async fn broadcast_board_delta_and_ack(
    room_state: P2pRoomState,
    app_state: Option<AppState>,
    board_id: String,
    mut delta: BoardDelta,
) {
    let route = {
        let guard = room_state.rooms_by_board.read().await;
        resolve_delta_route(&guard, &board_id)
    };
    let Some((topic_hex, secondary_tab_id)) = route else {
        // Bảng thuần local (chưa share P2P) -> không cần giữ cờ dirty_offline cho sync room.
        if let Some(state) = app_state {
            state.mark_board_dirty_offline(&board_id, false).await;
        }
        return;
    };
    let Some(core) = room_state.core.read().await.clone() else {
        // Đang offline / core chưa sẵn sàng -> giữ dirty_offline = true để khi reconnect sẽ merge.
        fsd_core::utils::log_warn(&format!(
            "[p2p] core chưa sẵn sàng, giữ thay đổi offline ({board_id}) để merge khi kết nối lại"
        ));
        return;
    };
    let Ok(topic_id) = FSDCore::parse_topic_id_hex(&topic_hex) else {
        return;
    };
    // Đảm bảo mọi ảnh mới/sửa trong delta (kể cả ảnh chèn lúc offline trước khi core chạy)
    // đều đã được nạp vào iroh-blobs và chuẩn hoá sang BLAKE3 trước khi gửi lên Loro phòng.
    if let Some(state) = app_state.as_ref() {
        let mut rewrites = ingest_nodes_assets(&core, state, &board_id, &mut delta.added).await;
        rewrites.extend(ingest_nodes_assets(&core, state, &board_id, &mut delta.updated).await);
        if !rewrites.is_empty() {
            let _ = state.rewrite_node_asset_refs(&board_id, &rewrites).await;
        }
    }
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
    let result = match secondary_tab_id {
        Some(tab_id) => {
            core.apply_tab_delta(&topic_id, &tab_id, added, updated, delta.removed_ids)
                .await
        }
        None => {
            core.apply_document_delta(&topic_id, added, updated, delta.removed_ids)
                .await
        }
    };
    match result {
        Ok(()) => {
            if let Some(state) = app_state {
                state.mark_board_dirty_offline(&board_id, false).await;
            }
        }
        Err(err) => {
            fsd_core::utils::log_warn(&format!(
                "[p2p] gửi delta thất bại ({board_id}), giữ thay đổi offline để merge lại: {err}"
            ));
        }
    }
}

/// Trả về `true` nếu board không share hoặc đã commit snapshot vào CRDT phòng thành công.
/// Trả về `false` nếu board đang share nhưng chưa commit được (ví dụ core chưa sẵn sàng),
/// để caller giữ `dirty_offline = true` bảo vệ snapshot cục bộ khỏi bị `DeltaApplied` ghi đè.
pub async fn broadcast_snapshot_changes(
    room_state: P2pRoomState,
    board_id: String,
    mut upserted: Vec<RoomSnapshotRecord>,
    removed_ids: Vec<String>,
) -> bool {
    if upserted.is_empty() && removed_ids.is_empty() {
        return true;
    }
    let route = {
        let guard = room_state.rooms_by_board.read().await;
        resolve_delta_route(&guard, &board_id)
    };
    let Some((topic_hex, secondary_tab_id)) = route else {
        return true;
    };
    let Some(core) = room_state.core.read().await.clone() else {
        return false;
    };
    let Ok(topic_id) = FSDCore::parse_topic_id_hex(&topic_hex) else {
        return false;
    };
    for snap in &mut upserted {
        snap.tab_id = secondary_tab_id.clone();
    }
    if let Err(err) = core
        .upsert_room_snapshots(&topic_id, upserted, removed_ids)
        .await
    {
        fsd_core::utils::log_warn(&format!(
            "[p2p] đồng bộ snapshot lên phòng thất bại ({board_id}): {err}"
        ));
        return false;
    }
    true
}

pub async fn broadcast_board_title(room_state: P2pRoomState, board_id: String, title: String) {
    let (topic_hex, is_local_override) = {
        let mut guard = room_state.rooms_by_board.write().await;
        let Some(entry) = guard.get_mut(&board_id) else {
            return;
        };
        if entry.use_remote_title && is_placeholder_board_title(&board_id, &title) {
            return;
        }
        let was_remote = entry.use_remote_title;
        // Nếu người dùng chủ động đổi tên tệp thì ngừng tự động ghi đè theo tên từ phòng
        entry.use_remote_title = false;
        entry.board_title = Some(title.clone());
        (entry.topic_hex.clone(), was_remote)
    };
    room_state.persist_rooms().await;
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

/// Nạp các tệp ảnh được tham chiếu bởi `nodes` vào `iroh-blobs` (`FsStore`).
/// Nếu `asset_ref` đang là tên tệp legacy (chưa phải mã BLAKE3), chuẩn hoá sang `assets/<blake3>.<ext>`,
/// cache bản sao local và trả về danh sách `(node_id, canonical_ref)` đã đổi.
async fn ingest_nodes_assets(
    core: &FSDCore,
    app_state: &AppState,
    board_id: &str,
    nodes: &mut [ShapeNode],
) -> Vec<(String, String)> {
    let assets_dir = app_state.boards_assets_dir(board_id);
    let mut rewrites = Vec::new();

    for node in nodes.iter_mut() {
        let Some(asset_ref) = node.asset_ref.clone() else {
            continue;
        };
        let Ok(name) = app_state.validate_board_asset_ref(board_id, &asset_ref) else {
            continue;
        };
        let path = assets_dir.join(&name);
        if !path.is_file() {
            continue;
        }
        match core.add_asset_file(&path).await {
            Ok(hash) => {
                if FSDCore::extract_asset_blob_hash(&asset_ref).is_none() {
                    let ext = Path::new(&name)
                        .extension()
                        .and_then(|e| e.to_str())
                        .map(|e| e.to_ascii_lowercase())
                        .filter(|e| !e.is_empty())
                        .unwrap_or_else(|| "png".to_string());
                    let canonical_ref = format!("assets/{hash}.{ext}");
                    if let Ok(bytes) = fs::read(&path) {
                        let _ = app_state.cache_board_asset(board_id, &canonical_ref, &bytes);
                    }
                    node.asset_ref = Some(canonical_ref.clone());
                    rewrites.push((node.id.clone(), canonical_ref));
                }
            }
            Err(err) => {
                fsd_core::utils::log_warn(&format!(
                    "[p2p] không nạp được ảnh {asset_ref} vào iroh-blobs ({board_id}): {err}"
                ));
            }
        }
    }

    rewrites
}

/// Nạp toàn bộ ảnh có sẵn trong `boards/<board_id>/assets/` vào `iroh-blobs` (`FsStore`) trước khi seed phòng,
/// đồng thời ghi ngược các `asset_ref` đã chuẩn hoá vào `AppState` để các delta về sau không bật ngược về tên legacy.
async fn ingest_board_assets_for_seed(
    core: &FSDCore,
    app_state: &AppState,
    board_id: &str,
    nodes: &mut [ShapeNode],
) -> Option<BoardDelta> {
    let rewrites = ingest_nodes_assets(core, app_state, board_id, nodes).await;

    // Nạp thêm các tệp ảnh còn lại trong thư mục `assets/` (ví dụ ảnh chỉ có trong snapshot lịch sử).
    let assets_dir = app_state.boards_assets_dir(board_id);
    if let Ok(entries) = fs::read_dir(&assets_dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_file() {
                let _ = core.add_asset_file(&path).await;
            }
        }
    }

    if rewrites.is_empty() {
        return None;
    }
    match app_state.rewrite_node_asset_refs(board_id, &rewrites).await {
        Ok(delta) => delta,
        Err(err) => {
            fsd_core::utils::log_warn(&format!(
                "[p2p] không ghi ngược được asset_ref đã chuẩn hoá vào AppState ({board_id}): {err}"
            ));
            None
        }
    }
}

#[tauri::command]
pub async fn create_p2p_invite(
    app: tauri::AppHandle,
    room_state: tauri::State<'_, P2pRoomState>,
    board_id: String,
    display_name: Option<String>,
    tabs: Option<Vec<RoomTabMeta>>,
) -> Result<String, String> {
    let owner_name = normalize_display_name(display_name);
    let existing_code = {
        let mut guard = room_state.rooms_by_board.write().await;
        if let Some(existing) = guard.get_mut(&board_id) {
            if !existing.join_code.is_empty() {
                let mut renamed = false;
                if owner_name != "You" {
                    if let Some(local) = existing.peers.get_mut("local") {
                        if local.display_name != owner_name {
                            local.display_name = owner_name.clone();
                            renamed = true;
                        }
                    }
                    let updated = build_share_state(&board_id, Some(existing));
                    let _ = app.emit(&format!("fsd://board/{board_id}/peers"), &updated);
                }
                Some((
                    existing.join_code.clone(),
                    existing.topic_hex.clone(),
                    renamed,
                ))
            } else {
                None
            }
        } else {
            None
        }
    };
    if let Some((code, topic_hex, renamed)) = existing_code {
        if renamed {
            room_state.persist_rooms().await;
            if let Some(core) = room_state.core.read().await.clone() {
                if let Ok(topic_id) = FSDCore::parse_topic_id_hex(&topic_hex) {
                    let in_editor = room_state.active_boards.read().await.contains(&board_id);
                    let _ = core
                        .set_presence_in_editor(&topic_id, in_editor, Some(&owner_name))
                        .await;
                }
            }
        }
        return Ok(code);
    }
    let core = room_state.require_core().await?;
    let local_peer_id = core.endpoint.id().to_string();
    let in_editor = room_state.active_boards.read().await.contains(&board_id);
    let (event_tx, event_rx) = mpsc::unbounded_channel();
    let topic_id = core
        .create_room(
            local_presence(local_peer_id.clone(), &owner_name, in_editor),
            event_tx,
        )
        .await
        .map_err(|e| e.to_string())?;
    let join_code = core
        .create_invite_code(&topic_id)
        .await
        .map_err(|e| e.to_string())?;
    let topic_hex = FSDCore::topic_id_to_hex(&topic_id);

    let app_state = app.state::<AppState>().inner().clone();
    let normalized_tabs = tabs.map(|raw| normalize_tabs(&board_id, raw));
    let primary_tab_meta = normalized_tabs
        .as_ref()
        .and_then(|list| list.iter().find(|t| t.id == board_id))
        .map(|t| (t.title.clone(), t.order));
    let mut seed_tabs: Vec<RoomTabState> = Vec::new();
    if let Some(list) = normalized_tabs.as_ref() {
        for t in list.iter().filter(|t| t.id != board_id) {
            let tab_nodes = match app_state.open_board_sync(&t.id) {
                Ok(mut snap) => {
                    if let Some(rewrite_delta) =
                        ingest_board_assets_for_seed(&core, &app_state, &t.id, &mut snap.nodes)
                            .await
                    {
                        let _ = app.emit(&format!("fsd://board/{}/delta", t.id), &rewrite_delta);
                    }
                    snap.nodes
                        .into_iter()
                        .filter_map(|n| serde_json::to_value(n).ok())
                        .collect()
                }
                Err(_) => Vec::new(),
            };
            seed_tabs.push(RoomTabState {
                id: t.id.clone(),
                title: t.title.clone(),
                order: t.order,
                nodes: tab_nodes,
            });
        }
    }

    let mut initial_title: Option<String> = None;
    if let Ok(mut snapshot) = app_state.open_board_sync(&board_id) {
        if let Some(rewrite_delta) =
            ingest_board_assets_for_seed(&core, &app_state, &board_id, &mut snapshot.nodes).await
        {
            let _ = app.emit(&format!("fsd://board/{board_id}/delta"), &rewrite_delta);
        }
        let seed_title = if is_placeholder_board_title(&board_id, &snapshot.meta.title) {
            ""
        } else {
            initial_title = Some(snapshot.meta.title.clone());
            snapshot.meta.title.as_str()
        };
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
            .seed_document_state(
                &topic_id,
                seed_title,
                nodes,
                snapshots,
                primary_tab_meta,
                seed_tabs,
            )
            .await
        {
            eprintln!("[p2p] khởi tạo dữ liệu phòng thất bại ({board_id}): {err}");
        }
        let secondary_tab_ids: Vec<String> = normalized_tabs
            .as_ref()
            .map(|tabs_list| {
                tabs_list
                    .iter()
                    .filter(|tab| tab.id != board_id)
                    .map(|tab| tab.id.clone())
                    .collect()
            })
            .unwrap_or_default();
        let initial_snapshot_records =
            collect_room_snapshot_records(&app_state, &board_id, &secondary_tab_ids).await;
        if let Err(err) = core
            .upsert_room_snapshots(&topic_id, initial_snapshot_records, Vec::new())
            .await
        {
            fsd_core::utils::log_warn(&format!(
                "[p2p] khởi tạo snapshot phòng thất bại ({board_id}): {err}"
            ));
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
            is_owner: true,
        },
    );
    let entry = P2pRoomEntry {
        topic_hex,
        join_code: join_code.clone(),
        owner_peer_id: Some(local_peer_id.clone()),
        local_peer_id,
        local_role: BoardAccessRole::CanEdit,
        peers,
        board_title: initial_title,
        use_remote_title: false,
        tabs: normalized_tabs,
        snapshots_migrated: true,
        connected_peers: HashSet::new(),
    };
    let share_state = build_share_state(&board_id, Some(&entry));
    room_state
        .rooms_by_board
        .write()
        .await
        .insert(board_id.clone(), entry);
    room_state.persist_rooms().await;
    let _ = app.emit(&format!("fsd://board/{board_id}/peers"), &share_state);
    spawn_core_event_forwarder(app, room_state.inner().clone(), app_state, event_rx);
    Ok(join_code)
}

#[tauri::command]
pub async fn sync_p2p_tabs(
    app: tauri::AppHandle,
    room_state: tauri::State<'_, P2pRoomState>,
    board_id: String,
    tabs: Vec<RoomTabMeta>,
) -> Result<(), String> {
    let (topic_hex, prev_tabs) = {
        let guard = room_state.rooms_by_board.read().await;
        let Some(entry) = guard.get(&board_id) else {
            return Ok(());
        };
        (entry.topic_hex.clone(), entry.tabs.clone().unwrap_or_default())
    };
    let core = room_state.require_core().await?;
    let topic_id = FSDCore::parse_topic_id_hex(&topic_hex).map_err(|e| e.to_string())?;
    let next_tabs = normalize_tabs(&board_id, tabs);
    let app_state = app.state::<AppState>().inner().clone();

    let prev_map: HashMap<&str, &RoomTabMeta> =
        prev_tabs.iter().map(|t| (t.id.as_str(), t)).collect();
    let next_ids: std::collections::HashSet<&str> =
        next_tabs.iter().map(|t| t.id.as_str()).collect();

    if let Some(primary) = next_tabs.iter().find(|t| t.id == board_id) {
        let changed = prev_map
            .get(board_id.as_str())
            .is_none_or(|p| p.title != primary.title || p.order != primary.order);
        if changed {
            core.sync_primary_tab_meta(&topic_id, &primary.title, primary.order)
                .await
                .map_err(|e| format!("Không thể đồng bộ tab chính: {e}"))?;
        }
    }

    for tab in &next_tabs {
        if tab.id == board_id {
            continue;
        }
        let prev = prev_map.get(tab.id.as_str());
        let is_new = prev.is_none();
        let changed = prev.is_none_or(|p| p.title != tab.title || p.order != tab.order);
        if changed {
            let seed_nodes = if is_new {
                app_state
                    .open_board_sync(&tab.id)
                    .map(|snap| {
                        snap.nodes
                            .into_iter()
                            .filter_map(|n| serde_json::to_value(n).ok())
                            .collect()
                    })
                    .unwrap_or_default()
            } else {
                Vec::new()
            };
            core.sync_tab_meta(&topic_id, &tab.id, &tab.title, tab.order, seed_nodes)
                .await
                .map_err(|e| format!("Không thể đồng bộ tab {}: {e}", tab.title))?;
            if is_new {
                let tab_snaps = app_state
                    .export_room_snapshot_records_async(&tab.id, Some(tab.id.clone()))
                    .await;
                if !tab_snaps.is_empty() {
                    if let Err(err) = core
                        .upsert_room_snapshots(&topic_id, tab_snaps, Vec::new())
                        .await
                    {
                        fsd_core::utils::log_warn(&format!(
                            "[p2p] đồng bộ snapshot tab mới thất bại ({}): {err}",
                            tab.id
                        ));
                    }
                }
            }
        }
    }

    for old in &prev_tabs {
        if old.id != board_id && !next_ids.contains(old.id.as_str()) {
            core.delete_tab(&topic_id, &old.id)
                .await
                .map_err(|e| format!("Không thể xóa tab {}: {e}", old.title))?;
        }
    }

    let share_state = {
        let mut guard = room_state.rooms_by_board.write().await;
        if let Some(entry) = guard.get_mut(&board_id) {
            entry.tabs = Some(next_tabs);
            Some(build_share_state(&board_id, Some(entry)))
        } else {
            None
        }
    };
    if let Some(state) = share_state {
        room_state.persist_rooms().await;
        let _ = app.emit(&format!("fsd://board/{board_id}/peers"), &state);
    }
    Ok(())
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
    let invite = RoomInvite::decode(trimmed).map_err(|_| "Mã mời P2P không hợp lệ.".to_string())?;
    let target_topic_hex = FSDCore::topic_id_to_hex(&invite.topic_id);
    if room_state
        .closed_topics
        .read()
        .await
        .contains(&target_topic_hex.to_ascii_lowercase())
    {
        return Err("Phòng này đã bị chủ phòng đóng.".to_string());
    }
    let peer_name = normalize_display_name(display_name);

    // Nếu phòng đã được mở (hoặc khôi phục tự động), chỉ cập nhật tên hiển thị thay vì tạo listener trùng lặp
    let already_open = {
        let mut guard = room_state.rooms_by_board.write().await;
        if let Some(existing) = guard.get_mut(&board_id) {
            if existing.topic_hex == target_topic_hex {
                let mut renamed = false;
                if peer_name != "You" {
                    if let Some(local) = existing.peers.get_mut("local") {
                        if local.display_name != peer_name {
                            local.display_name = peer_name.clone();
                            renamed = true;
                        }
                    }
                }
                let state = build_share_state(&board_id, Some(existing));
                Some((state, existing.topic_hex.clone(), renamed))
            } else {
                None
            }
        } else {
            None
        }
    };
    if let Some((state, topic_hex, renamed)) = already_open {
        if renamed {
            room_state.persist_rooms().await;
            if let Some(core) = room_state.core.read().await.clone() {
                if let Ok(topic_id) = FSDCore::parse_topic_id_hex(&topic_hex) {
                    let in_editor = room_state.active_boards.read().await.contains(&board_id);
                    let _ = core
                        .set_presence_in_editor(&topic_id, in_editor, Some(&peer_name))
                        .await;
                }
            }
        }
        let _ = app.emit(&format!("fsd://board/{board_id}/peers"), &state);
        return Ok(());
    }

    let core = room_state.require_core().await?;
    let local_peer_id = core.endpoint.id().to_string();
    let in_editor = room_state.active_boards.read().await.contains(&board_id);
    let (event_tx, event_rx) = mpsc::unbounded_channel();
    let topic_id = core
        .join_room_by_invite(
            trimmed,
            None,
            local_presence(local_peer_id.clone(), &peer_name, in_editor),
            event_tx,
        )
        .await
        .map_err(|e| e.to_string())?;

    let app_state = app.state::<AppState>().inner().clone();
    let initial_role = map_room_role_to_access(core.get_my_role(&topic_id).await);
    let all_roles = core.get_all_peer_roles(&topic_id).await;
    let mut peers = HashMap::new();
    peers.insert(
        "local".to_string(),
        RoomPeerPresence {
            peer_id: "local".to_string(),
            display_name: peer_name,
            role: initial_role,
            online: true,
            is_owner: false,
        },
    );
    let mut entry = P2pRoomEntry {
        topic_hex: FSDCore::topic_id_to_hex(&topic_id),
        join_code: trimmed.to_string(),
        local_peer_id,
        owner_peer_id: None,
        local_role: initial_role,
        peers,
        board_title: None,
        use_remote_title: use_remote_title.unwrap_or(false),
        tabs: None,
        snapshots_migrated: true,
        connected_peers: HashSet::new(),
    };
    reconcile_peer_roles(&mut entry, &all_roles);
    let share_state = build_share_state(&board_id, Some(&entry));
    room_state
        .rooms_by_board
        .write()
        .await
        .insert(board_id.clone(), entry);
    room_state.persist_rooms().await;
    if initial_role == BoardAccessRole::CanEdit {
        if let Some((local_doc, true)) = app_state.get_local_loro_snapshot(&board_id).await {
            match core.merge_local_doc_into_room(&topic_id, &local_doc).await {
                Ok(fresh_conflicts) => {
                    app_state.mark_board_dirty_offline(&board_id, false).await;
                    if !fresh_conflicts.is_empty() {
                        let _ = app.emit(
                            &format!("fsd://board/{board_id}/conflicts"),
                            &fresh_conflicts,
                        );
                    }
                }
                Err(err) => {
                    fsd_core::utils::log_warn(&format!(
                        "[p2p] merge local doc khi join room thất bại ({board_id}): {err}"
                    ));
                }
            }
        }
    }
    // Hydrate snapshot sẵn có trong room doc (trường hợp rejoin khi rooms/<topic>.fsd đã khớp frontiers).
    if let Some(doc_state) = core.get_document_state(&topic_id).await {
        if doc_state.snapshots_synced {
            let secondary_tab_ids: Vec<String> = doc_state
                .tabs
                .iter()
                .filter(|tab| tab.id != board_id)
                .map(|tab| tab.id.clone())
                .collect();
            reconcile_room_snapshots_to_local(
                &app,
                &app_state,
                &board_id,
                &secondary_tab_ids,
                &doc_state.snapshot_records,
            )
            .await;
        }
    }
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
    let route = {
        let guard = room_state.rooms_by_board.read().await;
        resolve_delta_route(&guard, &board_id)
    };
    let Some((topic_hex, _)) = route else {
        return Ok(());
    };
    if room_state.board_role(&board_id).await == BoardAccessRole::Kicked {
        return Ok(());
    }
    let core = room_state.require_core().await?;
    let topic_id = FSDCore::parse_topic_id_hex(&topic_hex).map_err(|e| e.to_string())?;
    let _ = &payload.peer_id;
    core.update_cursor_on_sheet(
        &topic_id,
        payload.x,
        payload.y,
        payload.sheet_id,
        payload.selected_ids,
    )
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
pub async fn set_p2p_room_active(
    app: tauri::AppHandle,
    room_state: tauri::State<'_, P2pRoomState>,
    board_id: String,
    active: bool,
    display_name: Option<String>,
) -> Result<(), String> {
    {
        let mut active_boards = room_state.active_boards.write().await;
        if active {
            active_boards.insert(board_id.clone());
        } else {
            active_boards.remove(&board_id);
        }
    }
    let incoming_name = display_name
        .map(|s| {
            s.trim()
                .chars()
                .take(MAX_PEER_DISPLAY_NAME_CHARS)
                .collect::<String>()
        })
        .filter(|s| !s.is_empty() && !is_hex_endpoint_id(s));

    let active_target = {
        let mut guard = room_state.rooms_by_board.write().await;
        let root_board_id = if guard.contains_key(&board_id) {
            Some(board_id.clone())
        } else {
            guard.iter().find_map(|(root_id, entry)| {
                entry
                    .tabs
                    .as_deref()
                    .is_some_and(|tabs| tabs.iter().any(|t| t.id == board_id))
                    .then(|| root_id.clone())
            })
        };
        let Some(root_board_id) = root_board_id else {
            return Ok(());
        };
        guard
            .get_mut(&root_board_id)
            .filter(|e| e.local_role != BoardAccessRole::Kicked)
            .map(|entry| {
                let mut renamed_state = None;
                if let Some(ref candidate) = incoming_name {
                    if !is_generic_peer_name(candidate) {
                        if let Some(local) = entry.peers.get_mut("local") {
                            if is_generic_peer_name(&local.display_name)
                                || is_hex_endpoint_id(&local.display_name)
                            {
                                local.display_name = candidate.clone();
                                renamed_state =
                                    Some(build_share_state(&root_board_id, Some(entry)));
                            }
                        }
                    }
                }
                let effective_name = entry
                    .peers
                    .get("local")
                    .map(|p| p.display_name.trim().to_string())
                    .filter(|n| !n.is_empty() && !is_hex_endpoint_id(n))
                    .or_else(|| incoming_name.clone());
                (
                    root_board_id,
                    entry.topic_hex.clone(),
                    effective_name,
                    renamed_state,
                )
            })
    };
    let Some((root_board_id, topic_hex, effective_name, renamed_state)) = active_target else {
        return Ok(());
    };
    if let Some(state) = renamed_state {
        room_state.persist_rooms().await;
        let _ = app.emit(&format!("fsd://board/{root_board_id}/peers"), &state);
    }
    let Some(core) = room_state.core.read().await.clone() else {
        return Ok(());
    };
    let Ok(topic_id) = FSDCore::parse_topic_id_hex(&topic_hex) else {
        return Ok(());
    };
    if let Err(err) = core
        .set_presence_in_editor(&topic_id, active, effective_name.as_deref())
        .await
    {
        eprintln!("[p2p] cập nhật trạng thái hiện diện thất bại ({board_id}): {err}");
    }
    Ok(())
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
    let (topic_hex, local_peer_id) = room_state
        .rooms_by_board
        .read()
        .await
        .get(&board_id)
        .map(|e| (e.topic_hex.clone(), e.local_peer_id.clone()))
        .ok_or_else(|| "Phòng P2P chưa được mở".to_string())?;
    if peer_id == "local" || (!local_peer_id.is_empty() && peer_id == local_peer_id) {
        return Err("Chủ phòng không thể tự thay đổi quyền của chính mình.".to_string());
    }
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
            display_name: String::new(),
            role,
            online: true,
            is_owner: false,
        });
        peer.role = role;
        if role == BoardAccessRole::Kicked {
            peer.online = false;
        }
        build_share_state(&board_id, Some(entry))
    };
    room_state.persist_rooms().await;
    let _ = app.emit(&format!("fsd://board/{board_id}/peers"), &state);
    Ok(state)
}

#[tauri::command]
pub async fn kick_p2p_peer(
    app: tauri::AppHandle,
    room_state: tauri::State<'_, P2pRoomState>,
    board_id: String,
    peer_id: String,
) -> Result<RoomShareState, String> {
    let (topic_hex, local_peer_id) = room_state
        .rooms_by_board
        .read()
        .await
        .get(&board_id)
        .map(|e| (e.topic_hex.clone(), e.local_peer_id.clone()))
        .ok_or_else(|| "Phòng P2P chưa được mở".to_string())?;
    if peer_id == "local" || (!local_peer_id.is_empty() && peer_id == local_peer_id) {
        return Err("Chủ phòng không thể tự đuổi chính mình.".to_string());
    }
    let core = room_state.require_core().await?;
    let topic_id = FSDCore::parse_topic_id_hex(&topic_hex).map_err(|e| e.to_string())?;
    core.kick_peer(&topic_id, &peer_id)
        .await
        .map_err(|err| format!("Không thể đuổi thành viên khỏi phòng: {err}"))?;

    let state = {
        let mut guard = room_state.rooms_by_board.write().await;
        let entry = guard
            .get_mut(&board_id)
            .ok_or_else(|| "Phòng P2P chưa được mở".to_string())?;
        let peer = entry.peers.entry(peer_id.clone()).or_insert(RoomPeerPresence {
            peer_id: peer_id.clone(),
            display_name: String::new(),
            role: BoardAccessRole::Kicked,
            online: false,
            is_owner: false,
        });
        peer.role = BoardAccessRole::Kicked;
        peer.online = false;
        build_share_state(&board_id, Some(entry))
    };
    room_state.persist_rooms().await;
    let _ = app.emit(&format!("fsd://board/{board_id}/peers"), &state);
    Ok(state)
}

#[tauri::command]
pub async fn close_p2p_room(
    app: tauri::AppHandle,
    room_state: tauri::State<'_, P2pRoomState>,
    board_id: String,
) -> Result<RoomShareState, String> {
    room_state.remove_board_room(&board_id).await;
    let state = build_share_state(&board_id, None);
    let _ = app.emit(&format!("fsd://board/{board_id}/peers"), &state);
    Ok(state)
}

#[tauri::command]
pub async fn get_merge_conflicts(
    room_state: tauri::State<'_, P2pRoomState>,
    board_id: String,
) -> Result<Vec<NodeConflict>, String> {
    let topic_hex = {
        let guard = room_state.rooms_by_board.read().await;
        resolve_delta_route(&guard, &board_id).map(|(hex, _)| hex)
    };
    let Some(hex) = topic_hex else {
        return Ok(Vec::new());
    };
    let Some(core) = room_state.core.read().await.clone() else {
        return Ok(Vec::new());
    };
    let topic_id = FSDCore::parse_topic_id_hex(&hex).map_err(|e| e.to_string())?;
    Ok(core.get_pending_conflicts(&topic_id).await)
}

#[tauri::command]
pub async fn resolve_merge_conflicts(
    app: tauri::AppHandle,
    room_state: tauri::State<'_, P2pRoomState>,
    board_id: String,
    choices: Vec<ConflictResolutionEntry>,
) -> Result<usize, String> {
    room_state.ensure_can_edit(&board_id).await?;
    let topic_hex = {
        let guard = room_state.rooms_by_board.read().await;
        resolve_delta_route(&guard, &board_id).map(|(hex, _)| hex)
    };
    let Some(hex) = topic_hex else {
        return Ok(0);
    };
    let core = room_state.require_core().await?;
    let topic_id = FSDCore::parse_topic_id_hex(&hex).map_err(|e| e.to_string())?;
    let applied = core
        .resolve_conflicts(&topic_id, choices)
        .await
        .map_err(|e| e.to_string())?;
    let remaining = core.get_pending_conflicts(&topic_id).await;
    let app_state = app.state::<AppState>().inner().clone();
    apply_remote_delta_snapshot(&app, room_state.inner(), &app_state, &hex).await;
    let _ = app.emit(&format!("fsd://board/{board_id}/conflicts"), &remaining);
    Ok(applied)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn role_mapping_matches_rbac_boundaries() {
        assert_eq!(map_room_role_to_access(RoomRole::Owner), BoardAccessRole::CanEdit);
        assert_eq!(map_room_role_to_access(RoomRole::Editor), BoardAccessRole::CanEdit);
        assert_eq!(map_room_role_to_access(RoomRole::ReadOnly), BoardAccessRole::CanView);
        assert_eq!(map_room_role_to_access(RoomRole::Kicked), BoardAccessRole::Kicked);

        assert_eq!(map_access_to_room_role(BoardAccessRole::CanEdit), RoomRole::Editor);
        assert_eq!(map_access_to_room_role(BoardAccessRole::CanView), RoomRole::ReadOnly);
        assert_eq!(map_access_to_room_role(BoardAccessRole::Kicked), RoomRole::Kicked);
    }

    #[test]
    fn kicked_role_marks_peer_offline_and_blocks_edit() {
        let mut peers = HashMap::new();
        peers.insert(
            "guest-1".to_string(),
            RoomPeerPresence {
                peer_id: "guest-1".to_string(),
                display_name: "Guest".to_string(),
                role: BoardAccessRole::CanEdit,
                online: true,
                is_owner: false,
            },
        );
        peers.insert(
            "owner-1".to_string(),
            RoomPeerPresence {
                peer_id: "owner-1".to_string(),
                display_name: "Owner".to_string(),
                role: BoardAccessRole::CanEdit,
                online: true,
                is_owner: true,
            },
        );
        let mut connected_peers = HashSet::new();
        connected_peers.insert("owner-1".to_string());
        let mut entry = P2pRoomEntry {
            topic_hex: "00".repeat(32),
            join_code: "fsd-invite:test".to_string(),
            local_peer_id: "guest-1".to_string(),
            owner_peer_id: Some("owner-1".to_string()),
            local_role: BoardAccessRole::CanEdit,
            peers,
            board_title: Some("Board".to_string()),
            use_remote_title: false,
            tabs: None,
            snapshots_migrated: false,
            connected_peers,
        };
        apply_role_changed(&mut entry, "guest-1", BoardAccessRole::Kicked);
        assert_eq!(entry.local_role, BoardAccessRole::Kicked);
        assert_eq!(entry.peers["guest-1"].role, BoardAccessRole::Kicked);
        assert!(!entry.peers["guest-1"].online);
        assert!(!entry.peers["owner-1"].online);
        assert!(entry.connected_peers.is_empty());

        let mut rooms = HashMap::new();
        rooms.insert("b1".to_string(), entry);
        let err = check_board_can_edit(&rooms, "b1").unwrap_err();
        assert!(err.contains("đuổi"), "unexpected error: {err}");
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
        assert!(default_state.is_owner);
        assert_eq!(default_state.join_code, "fsd-room:board-1");
        assert_eq!(default_state.role, BoardAccessRole::CanEdit);
        assert_eq!(default_state.peers.len(), 1);
        assert_eq!(default_state.peers[0].peer_id, "local");
        assert!(default_state.peers[0].is_owner);

        let mut peers = HashMap::new();
        peers.insert(
            "peer-b".to_string(),
            RoomPeerPresence {
                peer_id: "peer-b".to_string(),
                display_name: "B".to_string(),
                role: BoardAccessRole::CanView,
                online: true,
                is_owner: false,
            },
        );
        peers.insert(
            "peer-a".to_string(),
            RoomPeerPresence {
                peer_id: "peer-a".to_string(),
                display_name: "A".to_string(),
                role: BoardAccessRole::CanEdit,
                online: true,
                is_owner: false,
            },
        );
        let entry = P2pRoomEntry {
            topic_hex: "07".repeat(32),
            join_code: "fsd-invite:board-1".to_string(),
            local_peer_id: "endpoint-local".to_string(),
            owner_peer_id: Some("peer-a".to_string()),
            local_role: BoardAccessRole::CanView,
            peers,
            board_title: None,
            use_remote_title: false,
            tabs: None,
            snapshots_migrated: false,
                connected_peers: HashSet::new(),
        };
        let state = build_share_state("board-1", Some(&entry));
        assert!(state.is_shared);
        assert!(!state.is_owner);
        assert_eq!(state.role, BoardAccessRole::CanView);
        assert_eq!(state.peers[0].peer_id, "peer-a");
        assert!(state.peers[0].is_owner);
        assert_eq!(state.peers[1].peer_id, "peer-b");
        assert!(!state.peers[1].is_owner);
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
                is_owner: false,
            },
        );
        let mut entry = P2pRoomEntry {
            topic_hex: "07".repeat(32),
            join_code: "fsd-invite:board-1".to_string(),
            local_peer_id: "08f75bd547d96b2c4734".to_string(),
            owner_peer_id: Some("host-endpoint".to_string()),
            local_role: BoardAccessRole::CanView,
            peers,
            board_title: None,
            use_remote_title: false,
            tabs: None,
            snapshots_migrated: false,
                connected_peers: HashSet::new(),
        };

        apply_role_changed(&mut entry, "other-peer", BoardAccessRole::CanEdit);
        assert_eq!(entry.local_role, BoardAccessRole::CanView);
        assert_eq!(entry.peers["local"].role, BoardAccessRole::CanView);

        apply_role_changed(&mut entry, "08f75bd547d96b2c4734", BoardAccessRole::CanEdit);
        assert_eq!(entry.local_role, BoardAccessRole::CanEdit);
        assert_eq!(entry.peers["local"].role, BoardAccessRole::CanEdit);
    }

    #[test]
    fn normalize_tabs_and_resolve_delta_route_handle_secondary_tabs() {
        let normalized = normalize_tabs(
            "board-1",
            vec![
                RoomTabMeta {
                    id: "board-1-t2".to_string(),
                    title: "  Trang 2  ".to_string(),
                    order: 5,
                },
                RoomTabMeta {
                    id: "board-1-t2".to_string(),
                    title: "Duplicate".to_string(),
                    order: 1,
                },
            ],
        );
        assert_eq!(normalized.len(), 2);
        assert_eq!(normalized[0].id, "board-1");
        assert_eq!(normalized[0].order, 0);
        assert_eq!(normalized[1].id, "board-1-t2");
        assert_eq!(normalized[1].title, "Trang 2");
        assert_eq!(normalized[1].order, 1);

        let mut rooms = HashMap::new();
        rooms.insert(
            "board-1".to_string(),
            P2pRoomEntry {
                topic_hex: "aa".repeat(32),
                join_code: "fsd-invite:board-1".to_string(),
                local_peer_id: "local-id".to_string(),
                owner_peer_id: None,
                local_role: BoardAccessRole::CanEdit,
                peers: HashMap::new(),
                board_title: None,
                use_remote_title: false,
                tabs: Some(normalized),
                snapshots_migrated: false,
                connected_peers: HashSet::new(),
            },
        );

        assert_eq!(
            resolve_delta_route(&rooms, "board-1"),
            Some(("aa".repeat(32), None))
        );
        assert_eq!(
            resolve_delta_route(&rooms, "board-1-t2"),
            Some(("aa".repeat(32), Some("board-1-t2".to_string())))
        );
        assert_eq!(resolve_delta_route(&rooms, "unknown-tab"), None);
    }

    #[tokio::test]
    async fn persisted_rooms_roundtrip_and_reconcile_roles() {
        let dir = std::env::temp_dir().join(format!(
            "fsd-p2p-rooms-test-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let state = P2pRoomState::with_data_root(&dir);
        let mut peers = HashMap::new();
        peers.insert(
            "local".to_string(),
            RoomPeerPresence {
                peer_id: "local".to_string(),
                display_name: "Host".to_string(),
                role: BoardAccessRole::CanEdit,
                online: true,
                is_owner: false,
            },
        );
        peers.insert(
            "guest-1".to_string(),
            RoomPeerPresence {
                peer_id: "guest-1".to_string(),
                display_name: "Guest".to_string(),
                role: BoardAccessRole::CanEdit,
                online: true,
                is_owner: false,
            },
        );
        state.rooms_by_board.write().await.insert(
            "board-1".to_string(),
            P2pRoomEntry {
                topic_hex: "bb".repeat(32),
                join_code: "fsd-invite:test-code".to_string(),
                local_peer_id: "host-1".to_string(),
                owner_peer_id: None,
                local_role: BoardAccessRole::CanEdit,
                peers,
                board_title: Some("Team Design".to_string()),
                use_remote_title: false,
                tabs: Some(vec![RoomTabMeta {
                    id: "board-1".to_string(),
                    title: "Trang 1".to_string(),
                    order: 0,
                }]),
                snapshots_migrated: false,
                connected_peers: HashSet::new(),
            },
        );
        state.persist_rooms().await;

        let reloaded = P2pRoomState::with_data_root(&dir);
        let mut guard = reloaded.rooms_by_board.write().await;
        let entry = guard.get_mut("board-1").expect("restored room");
        assert_eq!(entry.join_code, "fsd-invite:test-code");
        assert_eq!(entry.local_role, BoardAccessRole::CanEdit);
        assert!(entry.peers["local"].online);
        assert!(!entry.peers["guest-1"].online);
        assert_eq!(entry.peers["guest-1"].role, BoardAccessRole::CanEdit);

        // Bảng rỗng (chưa đồng bộ) không được làm mất quyền đã lưu
        assert!(!reconcile_peer_roles(entry, &HashMap::new()));
        assert_eq!(entry.local_role, BoardAccessRole::CanEdit);
        assert_eq!(entry.peers["guest-1"].role, BoardAccessRole::CanEdit);

        // Bảng CRDT mới cập nhật đúng quyền và owner_peer_id của cả chủ phòng và khách
        let mut roles = HashMap::new();
        roles.insert("host-1".to_string(), RoomRole::Owner);
        roles.insert("guest-1".to_string(), RoomRole::ReadOnly);
        assert!(reconcile_peer_roles(entry, &roles));
        assert_eq!(entry.owner_peer_id.as_deref(), Some("host-1"));
        assert_eq!(entry.local_role, BoardAccessRole::CanEdit);
        assert_eq!(entry.peers["guest-1"].role, BoardAccessRole::CanView);
        let built = build_share_state("board-1", Some(entry));
        assert!(built.is_owner);
        assert!(built.peers.iter().find(|p| p.peer_id == "local").unwrap().is_owner);
        assert!(!built.peers.iter().find(|p| p.peer_id == "guest-1").unwrap().is_owner);

        drop(guard);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn remove_board_room_and_prune_missing_boards_sync_disk() {
        let dir = std::env::temp_dir().join(format!(
            "fsd-p2p-sync-clean-test-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let app_state = AppState::new(dir.clone());
        let room_state = P2pRoomState::with_data_root(&dir);
        let core_dir = dir.join("p2p");
        let key = FSDCore::load_or_create_secret_key(&core_dir).unwrap();
        let core = Arc::new(FSDCore::init(Some(key), core_dir.clone()).await.unwrap());
        room_state.set_core(core.clone()).await;

        let shared_hex = "cc".repeat(32);
        let solo_hex = "dd".repeat(32);
        let make_entry = |hex: &str| P2pRoomEntry {
            topic_hex: hex.to_string(),
            join_code: "fsd-invite:test".to_string(),
            local_peer_id: core.endpoint.id().to_string(),
            owner_peer_id: Some(core.endpoint.id().to_string()),
            local_role: BoardAccessRole::CanEdit,
            peers: HashMap::new(),
            board_title: None,
            use_remote_title: false,
            tabs: None,
            snapshots_migrated: false,
                connected_peers: HashSet::new(),
        };

        std::fs::create_dir_all(dir.join("boards").join("keep-board")).unwrap();
        std::fs::create_dir_all(core_dir.join("rooms")).unwrap();
        let shared_snap = core_dir.join("rooms").join(format!("{shared_hex}.fsd"));
        let solo_snap = core_dir.join("rooms").join(format!("{solo_hex}.fsd"));
        std::fs::write(&shared_snap, b"shared").unwrap();
        std::fs::write(&solo_snap, b"solo").unwrap();

        {
            let mut guard = room_state.rooms_by_board.write().await;
            guard.insert("keep-board".to_string(), make_entry(&shared_hex));
            guard.insert("dup-board".to_string(), make_entry(&shared_hex));
            guard.insert("gone-board".to_string(), make_entry(&solo_hex));
        }
        room_state.persist_rooms().await;

        // Xóa dup-board: còn keep-board dùng chung shared_hex nên không xóa snapshot và chưa đánh dấu đóng phòng
        room_state.remove_board_room("dup-board").await;
        assert!(shared_snap.exists());
        assert!(!room_state.closed_topics.read().await.contains(&shared_hex));

        // prune_missing_boards phải gỡ gone-board (không tồn tại trong boards/)
        assert!(room_state.prune_missing_boards(&app_state).await);
        assert!(room_state.rooms_by_board.read().await.contains_key("keep-board"));
        assert!(!room_state.rooms_by_board.read().await.contains_key("gone-board"));

        // Xóa keep-board (board cuối cùng giữ shared_hex) -> xóa luôn shared_snap, đánh dấu closed_topics và cập nhật p2p-rooms.json
        room_state.remove_board_room("keep-board").await;
        assert!(!shared_snap.exists());
        assert!(room_state.closed_topics.read().await.contains(&shared_hex));
        let closed = build_closed_share_state("keep-board");
        assert!(!closed.is_shared);
        assert!(!closed.is_owner);
        assert_eq!(closed.role, BoardAccessRole::Kicked);
        assert!(closed.peers.is_empty());
        let reloaded = P2pRoomState::with_data_root(&dir);
        assert!(reloaded.rooms_by_board.read().await.is_empty());

        // Dọn nốt solo_snap mồ côi
        let pruned = core
            .prune_orphan_room_snapshots(&std::collections::HashSet::new())
            .await;
        assert_eq!(pruned, 1);
        assert!(!solo_snap.exists());

        core.shutdown().await;
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn placeholder_title_guard_preserves_remote_sync() {
        assert!(is_placeholder_board_title("1798218411815", "Board 1798218411815"));
        assert!(is_placeholder_board_title("1798218411815", "1798218411815.fsd"));
        assert!(is_placeholder_board_title("p2p-2d5b50fe", "room-2d5b50fe"));
        assert!(is_placeholder_board_title("p2p-2d5b50fe", "  .fsd "));
        assert!(!is_placeholder_board_title("p2p-2d5b50fe", "Team Design"));
        assert!(!is_placeholder_board_title("1798218411815", "Untitled"));

        let room_state = P2pRoomState::default();
        room_state.rooms_by_board.write().await.insert(
            "p2p-2d5b50fe".to_string(),
            P2pRoomEntry {
                topic_hex: "aa".repeat(32),
                join_code: "fsd-invite:test".to_string(),
                local_peer_id: "peer-1".to_string(),
                owner_peer_id: None,
                local_role: BoardAccessRole::CanEdit,
                peers: HashMap::new(),
                board_title: None,
                use_remote_title: true,
                tabs: None,
                snapshots_migrated: false,
                connected_peers: HashSet::new(),
            },
        );

        // Placeholder title must NOT disable use_remote_title or poison board_title.
        broadcast_board_title(
            room_state.clone(),
            "p2p-2d5b50fe".to_string(),
            "room-2d5b50fe".to_string(),
        )
        .await;
        {
            let guard = room_state.rooms_by_board.read().await;
            let entry = guard.get("p2p-2d5b50fe").unwrap();
            assert!(entry.use_remote_title);
            assert_eq!(entry.board_title, None);
        }

        // Explicit custom title disables remote overwrite and stores the new name.
        broadcast_board_title(
            room_state.clone(),
            "p2p-2d5b50fe".to_string(),
            "Ten Cua Toi".to_string(),
        )
        .await;
        {
            let guard = room_state.rooms_by_board.read().await;
            let entry = guard.get("p2p-2d5b50fe").unwrap();
            assert!(!entry.use_remote_title);
            assert_eq!(entry.board_title.as_deref(), Some("Ten Cua Toi"));
        }
    }

    #[test]
    fn concurrent_persist_rooms_never_errors_or_corrupts_json() {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("fsd-p2p-persist-race-{nanos}"));
        let state = P2pRoomState::with_data_root(&dir);

        let rt = tokio::runtime::Runtime::new().unwrap();
        rt.block_on(async {
            {
                let mut guard = state.rooms_by_board.write().await;
                guard.insert(
                    "board-1".to_string(),
                    P2pRoomEntry {
                        topic_hex: "11".repeat(32),
                        join_code: "fsd-invite:test".to_string(),
                        local_peer_id: "peer-local".to_string(),
                        owner_peer_id: Some("peer-local".to_string()),
                        local_role: BoardAccessRole::CanEdit,
                        peers: HashMap::new(),
                        board_title: Some("Board 1".to_string()),
                        use_remote_title: false,
                        tabs: None,
                        snapshots_migrated: false,
                connected_peers: HashSet::new(),
                    },
                );
            }

            let mut handles = Vec::new();
            for i in 0..16 {
                let st = state.clone();
                handles.push(tokio::spawn(async move {
                    for j in 0..15 {
                        {
                            let mut guard = st.rooms_by_board.write().await;
                            if let Some(entry) = guard.get_mut("board-1") {
                                entry.board_title = Some(format!("Board {i}-{j}"));
                            }
                        }
                        st.persist_rooms().await;
                    }
                }));
            }
            for h in handles {
                h.await.unwrap();
            }
        });

        let raw = fs::read_to_string(dir.join(P2P_ROOMS_FILE)).expect("p2p-rooms.json must exist");
        let parsed: HashMap<String, P2pRoomEntry> =
            serde_json::from_str(&raw).expect("p2p-rooms.json must be valid JSON");
        assert!(parsed.contains_key("board-1"));
        let _ = fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn ensure_can_edit_blocks_can_view_and_persists_rooms_0600() {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("fsd-p2p-rbac-guard-{nanos}"));
        let state = P2pRoomState::with_data_root(&dir);

        {
            let mut guard = state.rooms_by_board.write().await;
            guard.insert(
                "board-ro".to_string(),
                P2pRoomEntry {
                    topic_hex: "aa".repeat(32),
                    join_code: "fsd-invite:ro".to_string(),
                    local_peer_id: "guest-ro".to_string(),
                    owner_peer_id: Some("owner-1".to_string()),
                    local_role: BoardAccessRole::CanView,
                    peers: HashMap::new(),
                    board_title: Some("Read Only".to_string()),
                    use_remote_title: false,
                    tabs: Some(vec![
                        RoomTabMeta {
                            id: "board-ro".to_string(),
                            title: "Trang 1".to_string(),
                            order: 0,
                        },
                        RoomTabMeta {
                            id: "board-ro-t2".to_string(),
                            title: "Trang 2".to_string(),
                            order: 1,
                        },
                    ]),
                    snapshots_migrated: false,
                connected_peers: HashSet::new(),
                },
            );
            guard.insert(
                "board-rw".to_string(),
                P2pRoomEntry {
                    topic_hex: "bb".repeat(32),
                    join_code: "fsd-invite:rw".to_string(),
                    local_peer_id: "guest-rw".to_string(),
                    owner_peer_id: Some("owner-1".to_string()),
                    local_role: BoardAccessRole::CanEdit,
                    peers: HashMap::new(),
                    board_title: Some("Editable".to_string()),
                    use_remote_title: false,
                    tabs: Some(vec![
                        RoomTabMeta {
                            id: "board-rw".to_string(),
                            title: "Trang 1".to_string(),
                            order: 0,
                        },
                        RoomTabMeta {
                            id: "board-rw-t2".to_string(),
                            title: "Trang 2".to_string(),
                            order: 1,
                        },
                    ]),
                    snapshots_migrated: false,
                connected_peers: HashSet::new(),
                },
            );
        }

        // Unshared solo board is allowed
        assert!(state.ensure_can_edit("solo-board").await.is_ok());
        assert!(state.ensure_can_edit_sync("solo-board").is_ok());

        // CanView blocks both primary board and secondary tabs
        assert!(state.ensure_can_edit("board-ro").await.is_err());

        // Ghi ảnh đi qua cùng lớp chặn: Can view không tạo được tệp nào.
        let app_state = crate::AppState::new(dir.clone());
        let add = |board: &str| {
            crate::add_board_asset_impl(
                app_state.clone(),
                Some(&state),
                board.to_string(),
                "png".to_string(),
                vec![1, 2, 3],
            )
        };
        assert!(add("board-ro").await.is_err());
        assert!(!app_state.boards_assets_dir("board-ro").exists());
        assert!(add("solo-board").await.is_ok());
        assert!(state.ensure_can_edit_sync("board-ro").is_err());
        assert!(state.ensure_can_edit("board-ro-t2").await.is_err());
        assert!(state.ensure_can_edit_sync("board-ro-t2").is_err());

        // CanEdit allows both primary board and secondary tabs
        assert!(state.ensure_can_edit("board-rw").await.is_ok());
        assert!(state.ensure_can_edit_sync("board-rw").is_ok());
        assert!(state.ensure_can_edit("board-rw-t2").await.is_ok());
        assert!(state.ensure_can_edit_sync("board-rw-t2").is_ok());

        state.persist_rooms().await;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let meta = fs::metadata(dir.join(P2P_ROOMS_FILE)).expect("p2p-rooms.json must exist");
            assert_eq!(meta.permissions().mode() & 0o777, 0o600);
        }

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn ai_cursor_payload_namespaces_peer_id_and_sanitizes_name() {
        let regular = fsd_core::core::CursorUpdate {
            peer_id: "peer-123".to_string(),
            x: 10.0,
            y: 20.0,
            sheet_id: Some("sheet-1".to_string()),
            is_ai: None,
            selected_ids: Vec::new(),
            peer_name: None,
            seq: 0,
        };
        let regular_payload = build_cursor_ephemeral_payload(&regular, "An");
        assert_eq!(regular_payload["peerId"], "peer-123");
        assert_eq!(regular_payload["peerName"], "An");
        assert_eq!(regular_payload["sheetId"], "sheet-1");

        let ai = fsd_core::core::CursorUpdate {
            peer_id: "peer-123".to_string(),
            x: 150.0,
            y: 240.0,
            sheet_id: None,
            is_ai: Some(true),
            selected_ids: Vec::new(),
            peer_name: Some("  Claude  ".to_string()),
            seq: 0,
        };
        let ai_payload = build_cursor_ephemeral_payload(&ai, "An");
        assert_eq!(ai_payload["peerId"], "peer-123:ai");
        assert_eq!(ai_payload["peerName"], "Claude · An");
        assert_eq!(ai_payload["cursor"]["x"], 150.0);
        assert_eq!(ai_payload["cursor"]["y"], 240.0);

        let fallback = fsd_core::core::CursorUpdate {
            peer_name: Some("   ".to_string()),
            ..ai
        };
        let fallback_payload = build_cursor_ephemeral_payload(&fallback, "");
        assert_eq!(fallback_payload["peerName"], DEFAULT_AI_CURSOR_NAME);
    }

    #[test]
    fn raw_peer_id_detection_and_persisted_sanitization() {
        let hex_a = "a1b2c3d4".repeat(8);
        let hex_b = "01234567".repeat(8);
        let hex_local = "ff00aa11".repeat(8);

        assert!(is_raw_peer_id("", &hex_a));
        assert!(is_raw_peer_id(&hex_a, &hex_a));
        assert!(is_raw_peer_id(&hex_a.to_uppercase(), &hex_b));
        assert!(is_raw_peer_id("peer-1", "peer-1"));
        assert!(!is_raw_peer_id("Minh", &hex_a));
        assert!(!is_raw_peer_id("You", "local"));
        assert_eq!(normalize_display_name(Some(hex_a.clone())), "You");

        let mut peers = HashMap::new();
        peers.insert(
            "local".to_string(),
            RoomPeerPresence {
                peer_id: "local".to_string(),
                display_name: "Lâm".to_string(),
                role: BoardAccessRole::CanEdit,
                online: true,
                is_owner: true,
            },
        );
        // Self-duplicate entry matching local_peer_id should be removed.
        peers.insert(
            hex_local.clone(),
            RoomPeerPresence {
                peer_id: hex_local.clone(),
                display_name: hex_local.clone(),
                role: BoardAccessRole::CanEdit,
                online: true,
                is_owner: true,
            },
        );
        // Legacy corrupted offline CanView ghost with raw hex ID as name.
        peers.insert(
            hex_a.clone(),
            RoomPeerPresence {
                peer_id: hex_a.clone(),
                display_name: hex_a.clone(),
                role: BoardAccessRole::CanView,
                online: true,
                is_owner: false,
            },
        );
        // Named remote peer should survive intact.
        peers.insert(
            hex_b.clone(),
            RoomPeerPresence {
                peer_id: hex_b.clone(),
                display_name: "An".to_string(),
                role: BoardAccessRole::CanEdit,
                online: true,
                is_owner: false,
            },
        );

        let mut entry = P2pRoomEntry {
            topic_hex: "aa".repeat(32),
            join_code: "fsd-invite:test".to_string(),
            local_peer_id: hex_local.clone(),
            owner_peer_id: Some(hex_local.clone()),
            local_role: BoardAccessRole::CanEdit,
            peers,
            board_title: Some("Team".to_string()),
            use_remote_title: false,
            tabs: None,
            snapshots_migrated: false,
            connected_peers: HashSet::new(),
        };

        assert!(sanitize_persisted_room_entry(&mut entry));
        assert!(!entry.peers.contains_key(&hex_local));
        // Raw hex peer key stays for reconnect bootstrap, but its display_name is cleared.
        assert_eq!(entry.peers[&hex_a].display_name, "");
        assert_eq!(entry.peers[&hex_b].display_name, "An");

        // build_share_state omits the unnamed offline CanView ghost and never surfaces raw hex IDs.
        let share = build_share_state("board-1", Some(&entry));
        let ids: Vec<&str> = share.peers.iter().map(|p| p.peer_id.as_str()).collect();
        assert_eq!(ids, vec![hex_b.as_str(), "local"]);
        assert!(share.peers.iter().all(|p| !is_hex_endpoint_id(&p.display_name)));
    }

    #[test]
    fn apply_presence_update_rejects_raw_ids_and_prevents_generic_downgrade() {
        let peer_a = "11223344".repeat(8);
        let peer_local = "99887766".repeat(8);
        let mut entry = P2pRoomEntry {
            topic_hex: "bb".repeat(32),
            join_code: "fsd-invite:test".to_string(),
            local_peer_id: peer_local.clone(),
            owner_peer_id: Some(peer_local.clone()),
            local_role: BoardAccessRole::CanEdit,
            peers: HashMap::new(),
            board_title: None,
            use_remote_title: false,
            tabs: None,
            snapshots_migrated: false,
            connected_peers: HashSet::new(),
        };

        // Raw hex ID as display name must not insert a raw-ID member.
        let raw_presence = PeerPresence {
            peer_id: peer_a.clone(),
            display_name: peer_a.clone(),
            color: "#000000".to_string(),
            in_editor: true,
        };
        assert!(!apply_presence_update(&mut entry, &raw_presence, BoardAccessRole::CanView));
        assert!(!entry.peers.contains_key(&peer_a));

        // Valid name inserts peer cleanly.
        let named_presence = PeerPresence {
            peer_id: peer_a.clone(),
            display_name: "Minh".to_string(),
            color: "#000000".to_string(),
            in_editor: true,
        };
        assert!(apply_presence_update(&mut entry, &named_presence, BoardAccessRole::CanEdit));
        assert_eq!(entry.peers[&peer_a].display_name, "Minh");
        assert!(entry.peers[&peer_a].online);

        // Stale generic "You" packet must NOT overwrite "Minh", but still updates online state.
        let generic_presence = PeerPresence {
            peer_id: peer_a.clone(),
            display_name: "You".to_string(),
            color: "#000000".to_string(),
            in_editor: false,
        };
        assert!(!apply_presence_update(&mut entry, &generic_presence, BoardAccessRole::CanEdit));
        assert_eq!(entry.peers[&peer_a].display_name, "Minh");
        assert!(!entry.peers[&peer_a].online);

        // Explicit real rename updates and triggers persist.
        let renamed_presence = PeerPresence {
            peer_id: peer_a.clone(),
            display_name: "Minh Nguyễn".to_string(),
            color: "#000000".to_string(),
            in_editor: true,
        };
        assert!(apply_presence_update(&mut entry, &renamed_presence, BoardAccessRole::CanEdit));
        assert_eq!(entry.peers[&peer_a].display_name, "Minh Nguyễn");
        assert!(entry.peers[&peer_a].online);

        // Self-echo matching local_peer_id is ignored.
        let self_presence = PeerPresence {
            peer_id: peer_local.clone(),
            display_name: "Impostor".to_string(),
            color: "#000000".to_string(),
            in_editor: true,
        };
        assert!(!apply_presence_update(&mut entry, &self_presence, BoardAccessRole::CanEdit));
        assert!(!entry.peers.contains_key(&peer_local));
    }

    #[tokio::test]
    async fn handle_room_closed_topic_deletes_guest_board_and_preserves_owner() {
        let dir = std::env::temp_dir().join(format!(
            "fsd-p2p-room-closed-test-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let app_state = AppState::new(dir.clone());
        let room_state = P2pRoomState::with_data_root(&dir);
        let guest_topic_hex = "11".repeat(32);
        let owner_topic_hex = "22".repeat(32);

        let guest_board_dir = dir.join("boards").join("guest-board");
        let guest_tab_dir = dir.join("boards").join("guest-board-t2");
        let owner_board_dir = dir.join("boards").join("owner-board");
        std::fs::create_dir_all(&guest_board_dir).unwrap();
        std::fs::create_dir_all(&guest_tab_dir).unwrap();
        std::fs::create_dir_all(&owner_board_dir).unwrap();

        let owner_peer_id = "aa".repeat(32);
        let local_peer_id = "bb".repeat(32);
        {
            let mut guard = room_state.rooms_by_board.write().await;
            guard.insert(
                "guest-board".to_string(),
                P2pRoomEntry {
                    topic_hex: guest_topic_hex.clone(),
                    join_code: "fsd-invite:guest".to_string(),
                    local_peer_id: local_peer_id.clone(),
                    owner_peer_id: Some(owner_peer_id.clone()),
                    local_role: BoardAccessRole::CanView,
                    peers: HashMap::new(),
                    board_title: Some("Guest View".to_string()),
                    use_remote_title: true,
                    tabs: Some(vec![
                        RoomTabMeta {
                            id: "guest-board".to_string(),
                            title: "Trang 1".to_string(),
                            order: 0,
                        },
                        RoomTabMeta {
                            id: "guest-board-t2".to_string(),
                            title: "Trang 2".to_string(),
                            order: 1,
                        },
                    ]),
                    snapshots_migrated: false,
                    connected_peers: HashSet::new(),
                },
            );
            guard.insert(
                "owner-board".to_string(),
                P2pRoomEntry {
                    topic_hex: owner_topic_hex.clone(),
                    join_code: "fsd-invite:owner".to_string(),
                    local_peer_id: local_peer_id.clone(),
                    owner_peer_id: Some(local_peer_id.clone()),
                    local_role: BoardAccessRole::CanEdit,
                    peers: HashMap::new(),
                    board_title: Some("Owner Room".to_string()),
                    use_remote_title: false,
                    tabs: None,
                    snapshots_migrated: false,
                    connected_peers: HashSet::new(),
                },
            );
        }
        {
            let mut active = room_state.active_boards.write().await;
            active.insert("guest-board".to_string());
            active.insert("guest-board-t2".to_string());
        }
        room_state.persist_rooms().await;

        let closed_guest =
            handle_room_closed_topic(&room_state, &app_state, &guest_topic_hex).await;
        assert_eq!(closed_guest, vec!["guest-board".to_string()]);
        assert!(room_state.closed_topics.read().await.contains(&guest_topic_hex));
        assert!(!room_state.rooms_by_board.read().await.contains_key("guest-board"));
        assert!(!room_state.active_boards.read().await.contains("guest-board"));
        assert!(!room_state.active_boards.read().await.contains("guest-board-t2"));
        assert!(!app_state.board_exists("guest-board").await);
        assert!(!app_state.board_exists("guest-board-t2").await);
        assert!(!guest_board_dir.exists());
        assert!(!guest_tab_dir.exists());

        // Reload từ disk cũng không còn bản ghi guest-board và vẫn giữ closed_topics
        let reloaded = P2pRoomState::with_data_root(&dir);
        assert!(!reloaded.rooms_by_board.read().await.contains_key("guest-board"));
        assert!(reloaded.closed_topics.read().await.contains(&guest_topic_hex));

        // Owner entry không bao giờ bị xóa bởi RoomClosed
        let closed_owner =
            handle_room_closed_topic(&room_state, &app_state, &owner_topic_hex).await;
        assert!(closed_owner.is_empty());
        assert!(room_state.rooms_by_board.read().await.contains_key("owner-board"));
        assert!(owner_board_dir.exists());

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn read_board_asset_impl_blocks_kicked_peer_even_when_cached_locally() {
        let dir = std::env::temp_dir().join(format!(
            "fsd-p2p-kicked-asset-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&dir).unwrap();
        let app_state = AppState::new(dir.clone());
        let room_state = P2pRoomState::with_data_root(&dir);

        let asset_ref = app_state
            .add_board_asset("board-kicked", "png", b"\x89PNG\r\n\x1a\ncached")
            .expect("write local asset");

        room_state.rooms_by_board.write().await.insert(
            "board-kicked".to_string(),
            P2pRoomEntry {
                topic_hex: "cc".repeat(32),
                join_code: "code-kicked".to_string(),
                local_role: BoardAccessRole::Kicked,
                owner_peer_id: Some("peer-owner".to_string()),
                local_peer_id: "peer-me".to_string(),
                peers: HashMap::new(),
                board_title: None,
                use_remote_title: false,
                tabs: None,
                snapshots_migrated: false,
                connected_peers: HashSet::new(),
            },
        );

        let err = crate::read_board_asset_impl(
            app_state,
            Some(&room_state),
            None,
            "board-kicked".to_string(),
            asset_ref,
        )
        .await;
        assert!(err.is_err(), "kicked peer must not read locally cached board asset");

        let _ = fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn ingest_board_assets_for_seed_loads_local_and_normalizes_legacy_refs() {
        let dir = std::env::temp_dir().join(format!(
            "fsd-p2p-ingest-seed-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&dir).unwrap();
        let app_state = AppState::new(dir.clone());
        let core = FSDCore::init(None, dir.join("p2p")).await.expect("init core");

        let legacy_bytes = b"\x89PNG\r\n\x1a\nlegacy-fsd-image".to_vec();
        let legacy_ref = app_state
            .add_board_asset("board-seed", "png", &legacy_bytes)
            .expect("save legacy asset");
        assert!(
            FSDCore::extract_asset_blob_hash(&legacy_ref).is_none(),
            "legacy DefaultHasher ref should not be a 64-char BLAKE3 hash"
        );

        let mut nodes = vec![ShapeNode {
            id: "img-1".to_string(),
            kind: fsd_contract::ShapeKind::Image,
            name: "Hero".to_string(),
            x: 0.0,
            y: 0.0,
            width: 100.0,
            height: 80.0,
            rotation: 0.0,
            z_index: 1,
            locked: false,
            visible: true,
            group_id: None,
            text: None,
            asset_ref: Some(legacy_ref),
            style: fsd_contract::ShapeStyle::default(),
        }];

        // Tạo sẵn board chứa node legacy trong AppState để kiểm tra rewrite ghi ngược vào AppState.
        let _ = app_state
            .dispatch_command_with_delta(
                "board-seed",
                fsd_contract::BoardCommand::CreateShapes {
                    nodes: nodes.clone(),
                },
            )
            .expect("create legacy image node in AppState");

        let rewrite_delta =
            ingest_board_assets_for_seed(&core, &app_state, "board-seed", &mut nodes)
                .await
                .expect("rewrite delta returned for legacy node");
        assert_eq!(rewrite_delta.updated.len(), 1);

        let normalized_ref = nodes[0].asset_ref.as_deref().expect("asset_ref kept");
        let hash = FSDCore::extract_asset_blob_hash(normalized_ref)
            .expect("legacy ref must be normalized to BLAKE3");
        assert!(normalized_ref.ends_with(".png"));
        assert_eq!(
            rewrite_delta.updated[0].asset_ref.as_deref(),
            Some(normalized_ref)
        );
        assert_eq!(
            core.get_asset_bytes(&hash).await.expect("get blob"),
            Some(legacy_bytes.clone())
        );
        assert_eq!(
            app_state
                .read_board_asset("board-seed", normalized_ref)
                .expect("cached canonical local asset"),
            legacy_bytes
        );

        // Di chuyển node sau khi seed: delta phát ra phải giữ nguyên mã BLAKE3 64 ký tự, không bật ngược về legacy_ref.
        let (_, moved_delta) = app_state
            .dispatch_command_with_delta(
                "board-seed",
                fsd_contract::BoardCommand::CommitTransform {
                    transforms: vec![fsd_contract::ShapeTransform {
                        id: "img-1".to_string(),
                        x: 42.0,
                        y: 64.0,
                        width: 100.0,
                        height: 80.0,
                        rotation: 0.0,
                        name: None,
                        text: None,
                    }],
                },
            )
            .expect("commit transform after seed");
        assert_eq!(moved_delta.updated.len(), 1);
        assert_eq!(
            moved_delta.updated[0].asset_ref.as_deref(),
            Some(normalized_ref),
            "subsequent CommitTransform must keep canonical BLAKE3 asset_ref in AppState"
        );

        core.shutdown().await;
        let _ = fs::remove_dir_all(&dir);
    }
}
