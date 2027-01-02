#![recursion_limit = "256"]

use std::path::PathBuf;
#[cfg(target_os = "macos")]
use tauri::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem, Submenu};
use tauri::{Emitter, Manager};

mod commands;
pub mod mcp;
pub mod mcp_bridge;

pub use commands::export::{
    pick_export_folder, pick_save_png_path, save_png_batch, save_png_file,
};
pub use commands::fsd::{
    dismiss_storage_warning, export_fsd_archive, get_linked_fsd_path, get_storage_warnings,
    open_fsd_archive, pick_open_fsd_path, pick_save_fsd_path, AppState, FsdBundle, FsdSyncEvent,
    StoredBoardRecord, UndoRedoResult, UndoRedoState,
};
pub use commands::p2p::{
    close_p2p_room, create_p2p_invite, get_merge_conflicts, get_p2p_room_state, join_p2p_room,
    kick_p2p_peer, resolve_merge_conflicts, set_p2p_peer_role, set_p2p_room_active, sync_p2p_tabs,
    update_p2p_cursor, P2pRoomState, RoomPeerPresence, RoomShareState, RoomTabMeta,
};

pub fn list_boards_impl(state: &AppState) -> Result<Vec<fsd_contract::BoardMeta>, String> {
    state.list_boards_sync()
}

pub fn open_board_impl(
    state: &AppState,
    board_id: String,
) -> Result<fsd_contract::BoardSnapshot, String> {
    state.open_board_sync(&board_id)
}

pub fn dispatch_command_impl(
    state: &AppState,
    board_id: String,
    command: fsd_contract::BoardCommand,
) -> Result<fsd_contract::BoardSnapshot, String> {
    state.dispatch_command_sync(&board_id, command)
}

/// Chặn Can view / Kicked trước khi ghi tệp vào assets của board.
pub(crate) async fn add_board_asset_impl(
    state: AppState,
    room_state: Option<&P2pRoomState>,
    board_id: String,
    extension: String,
    bytes: Vec<u8>,
) -> Result<String, String> {
    if let Some(room_state) = room_state {
        room_state.ensure_can_edit(&board_id).await?;
    }
    state.validate_board_asset(&board_id, &extension, &bytes)?;
    // Nếu P2P core đã sẵn sàng: nạp ảnh vào iroh-blobs (FsStore) và dùng mã BLAKE3 làm tên tệp
    // để peer khác trong Team Space tự tải được ảnh qua P2P.
    let blob_hash = if let Some(room_state) = room_state {
        if let Some(core) = room_state.core.read().await.clone() {
            match core.add_asset_bytes(bytes.clone()).await {
                Ok(hash) => Some(hash),
                Err(err) => {
                    fsd_core::utils::log_warn(&format!(
                        "[p2p] không nạp được ảnh vào iroh-blobs, dùng lưu local: {err}"
                    ));
                    None
                }
            }
        } else {
            None
        }
    } else {
        None
    };

    tokio::task::spawn_blocking(move || match blob_hash {
        Some(hash) => state.add_board_asset_with_stem(&board_id, &hash, &extension, &bytes),
        None => state.add_board_asset(&board_id, &extension, &bytes),
    })
    .await
    .map_err(|err| err.to_string())?
}

#[tauri::command]
async fn add_board_asset(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    board_id: String,
    extension: String,
    bytes: Vec<u8>,
) -> Result<String, String> {
    let room_state = app.try_state::<P2pRoomState>();
    add_board_asset_impl(
        state.inner().clone(),
        room_state.as_deref(),
        board_id,
        extension,
        bytes,
    )
    .await
}

pub(crate) async fn read_board_asset_impl(
    state: AppState,
    room_state: Option<&P2pRoomState>,
    app: Option<tauri::AppHandle>,
    board_id: String,
    asset_ref: String,
) -> Result<Vec<u8>, String> {
    // Luôn kiểm tra board_id, tiền tố `assets/` và quyền Kicked trước cả nhánh local lẫn nhánh fallback P2P.
    state.validate_board_asset_ref(&board_id, &asset_ref)?;
    if let Some(room_state) = room_state {
        if room_state.board_role(&board_id).await == fsd_contract::BoardAccessRole::Kicked {
            return Err("Bạn đã bị chủ phòng đuổi khỏi phòng này.".to_string());
        }
    }

    let local_state = state.clone();
    let local_board = board_id.clone();
    let local_ref = asset_ref.clone();
    let local_res =
        tokio::task::spawn_blocking(move || local_state.read_board_asset(&local_board, &local_ref))
            .await
            .map_err(|err| err.to_string())?;

    if let Ok(bytes) = local_res {
        return Ok(bytes);
    }

    // Chưa có file trên thư mục board local -> thử lấy từ iroh-blobs (FsStore) hoặc kéo từ peer trong phòng.
    if let Some(hash) = fsd_core::core::FSDCore::extract_asset_blob_hash(&asset_ref) {
        if let Some(room_state) = room_state {
            if let Some(core) = room_state.core.read().await.clone() {
                if let Ok(Some(bytes)) = core.get_asset_bytes(&hash).await {
                    // Cache xuống thư mục board local để lần sau mở offline và export `.fsd` đều có ảnh.
                    let cache_state = state.clone();
                    let cache_board = board_id.clone();
                    let cache_ref = asset_ref.clone();
                    let cache_bytes = bytes.clone();
                    let _ = tokio::task::spawn_blocking(move || {
                        cache_state.cache_board_asset(&cache_board, &cache_ref, &cache_bytes)
                    })
                    .await;
                    return Ok(bytes);
                }
            }

            if let Some(app_handle) = app {
                room_state
                    .ensure_board_asset(&board_id, &hash, app_handle)
                    .await;
            }
            // Trả buffer rỗng để FE biết ảnh đang được kéo P2P và chờ sự kiện `asset-ready`.
            return Ok(Vec::new());
        }
    }

    local_res
}

#[tauri::command]
async fn read_board_asset(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    board_id: String,
    asset_ref: String,
) -> Result<tauri::ipc::Response, String> {
    let room_state = app.try_state::<P2pRoomState>();
    read_board_asset_impl(
        state.inner().clone(),
        room_state.as_deref(),
        Some(app.clone()),
        board_id,
        asset_ref,
    )
    .await
    .map(tauri::ipc::Response::new)
}

#[tauri::command]
fn list_boards(state: tauri::State<'_, AppState>) -> Result<Vec<fsd_contract::BoardMeta>, String> {
    list_boards_impl(&state)
}

#[tauri::command]
async fn open_board(
    state: tauri::State<'_, AppState>,
    board_id: String,
) -> Result<fsd_contract::BoardSnapshot, String> {
    state.open_board_async(&board_id).await
}

#[tauri::command]
async fn rename_board(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    board_id: String,
    title: String,
) -> Result<fsd_contract::BoardMeta, String> {
    if let Some(room_state) = app.try_state::<P2pRoomState>() {
        room_state.ensure_can_edit(&board_id).await?;
    }
    let (meta, linked_path) = state
        .rename_board_and_linked_file(&board_id, &title)
        .await?;
    if let Some(path) = linked_path {
        let event = FsdSyncEvent {
            board_id: board_id.clone(),
            path: path.to_string_lossy().into_owned(),
            ok: true,
            error: None,
            title: Some(meta.title.clone()),
            renamed_from_finder: None,
        };
        let _ = app.emit(&format!("fsd://board/{board_id}/fsd-sync"), event);
    }
    state.schedule_sync_linked_fsd(board_id.clone(), Some(app.clone()));
    if let Some(room_state) = app.try_state::<P2pRoomState>() {
        let room_state = room_state.inner().clone();
        let next_title = meta.title.clone();
        tauri::async_runtime::spawn(async move {
            commands::p2p::broadcast_board_title(room_state, board_id, next_title).await;
        });
    }
    Ok(meta)
}

#[tauri::command]
async fn delete_board(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    board_id: String,
) -> Result<(), String> {
    state.delete_board_sync(&board_id)?;
    if let Some(room_state) = app.try_state::<P2pRoomState>() {
        room_state.remove_board_room(&board_id).await;
    }
    Ok(())
}

pub fn dispatch_command_with_persist(
    app: &tauri::AppHandle,
    state: &AppState,
    board_id: String,
    command: fsd_contract::BoardCommand,
) -> Result<fsd_contract::BoardSnapshot, String> {
    if let Some(room_state) = app.try_state::<P2pRoomState>() {
        room_state.ensure_can_edit_sync(&board_id)?;
    }
    let (snapshot, delta) = state.dispatch_command_with_delta(&board_id, command)?;
    let has_changes =
        !delta.added.is_empty() || !delta.updated.is_empty() || !delta.removed_ids.is_empty();
    if has_changes {
        let _ = app.emit(&format!("fsd://board/{board_id}/delta"), &delta);
        state.schedule_persist_json_only(board_id.clone());
        state.schedule_sync_linked_fsd(board_id.clone(), Some(app.clone()));
        if let Some(room_state) = app.try_state::<P2pRoomState>() {
            let room_state = room_state.inner().clone();
            let app_state = state.clone();
            tauri::async_runtime::spawn(async move {
                commands::p2p::broadcast_board_delta_and_ack(
                    room_state,
                    Some(app_state),
                    board_id,
                    delta,
                )
                .await;
            });
        }
    }
    Ok(snapshot)
}

#[tauri::command]
async fn dispatch_command(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    board_id: String,
    command: fsd_contract::BoardCommand,
) -> Result<fsd_contract::BoardSnapshot, String> {
    if let Some(room_state) = app.try_state::<P2pRoomState>() {
        room_state.ensure_can_edit(&board_id).await?;
    }
    let (snapshot, delta, persist_args) = state
        .dispatch_command_with_delta_async(&board_id, command)
        .await?;
    if persist_args.is_some() {
        let _ = app.emit(&format!("fsd://board/{board_id}/delta"), &delta);
        state.schedule_persist_json_only(board_id.clone());
        state.schedule_sync_linked_fsd(board_id.clone(), Some(app.clone()));
        if let Some(room_state) = app.try_state::<P2pRoomState>() {
            let room_state = room_state.inner().clone();
            let app_state = state.inner().clone();
            tauri::async_runtime::spawn(async move {
                commands::p2p::broadcast_board_delta_and_ack(
                    room_state,
                    Some(app_state),
                    board_id,
                    delta,
                )
                .await;
            });
        }
    }
    Ok(snapshot)
}

#[tauri::command]
async fn dispatch_command_delta(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    board_id: String,
    command: fsd_contract::BoardCommand,
) -> Result<fsd_contract::BoardDelta, String> {
    if let Some(room_state) = app.try_state::<P2pRoomState>() {
        room_state.ensure_can_edit(&board_id).await?;
    }
    let (delta, has_changes) = state
        .dispatch_command_delta_only_async(&board_id, command)
        .await?;
    if has_changes {
        let _ = app.emit(&format!("fsd://board/{board_id}/delta"), &delta);
        state.schedule_persist_json_only(board_id.clone());
        state.schedule_sync_linked_fsd(board_id.clone(), Some(app.clone()));
        if let Some(room_state) = app.try_state::<P2pRoomState>() {
            let room_state = room_state.inner().clone();
            let app_state = state.inner().clone();
            let delta_for_p2p = delta.clone();
            tauri::async_runtime::spawn(async move {
                commands::p2p::broadcast_board_delta_and_ack(
                    room_state,
                    Some(app_state),
                    board_id,
                    delta_for_p2p,
                )
                .await;
            });
        }
    }
    Ok(delta)
}

#[tauri::command]
async fn get_undo_redo_state(
    state: tauri::State<'_, AppState>,
    board_id: String,
) -> Result<UndoRedoState, String> {
    state.get_undo_redo_state_async(&board_id).await
}

async fn apply_undo_or_redo_command(
    app: &tauri::AppHandle,
    state: &AppState,
    board_id: String,
    is_redo: bool,
) -> Result<UndoRedoResult, String> {
    if let Some(room_state) = app.try_state::<P2pRoomState>() {
        room_state.ensure_can_edit(&board_id).await?;
    }
    let (result, delta, persist_args) = if is_redo {
        state.redo_board_async(&board_id).await?
    } else {
        state.undo_board_async(&board_id).await?
    };
    if let Some((board_dir, meta, document, doc)) = persist_args {
        let has_delta =
            !delta.added.is_empty() || !delta.updated.is_empty() || !delta.removed_ids.is_empty();
        if has_delta {
            let _ = app.emit(&format!("fsd://board/{board_id}/delta"), &delta);
        }
        state.schedule_persist(board_id.clone(), board_dir, meta, document, doc);
        state.schedule_sync_linked_fsd(board_id.clone(), Some(app.clone()));
        if has_delta {
            if let Some(room_state) = app.try_state::<P2pRoomState>() {
                let room_state = room_state.inner().clone();
                let app_state = state.clone();
                tauri::async_runtime::spawn(async move {
                    commands::p2p::broadcast_board_delta_and_ack(
                        room_state,
                        Some(app_state),
                        board_id,
                        delta,
                    )
                    .await;
                });
            }
        }
    }
    Ok(result)
}

#[tauri::command]
async fn undo_board(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    board_id: String,
) -> Result<UndoRedoResult, String> {
    apply_undo_or_redo_command(&app, state.inner(), board_id, false).await
}

#[tauri::command]
async fn redo_board(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    board_id: String,
) -> Result<UndoRedoResult, String> {
    apply_undo_or_redo_command(&app, state.inner(), board_id, true).await
}

#[tauri::command]
async fn list_snapshots(
    state: tauri::State<'_, AppState>,
    board_id: String,
) -> Result<Vec<commands::fsd::SnapshotSummary>, String> {
    state.list_snapshots_async(&board_id).await
}

#[tauri::command]
async fn create_snapshot(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    board_id: String,
    label: Option<String>,
    is_auto: Option<bool>,
) -> Result<Option<commands::fsd::SnapshotSummary>, String> {
    if let Some(room_state) = app.try_state::<P2pRoomState>() {
        room_state.ensure_can_edit(&board_id).await?;
    }
    let (summary, room_record, pruned_ids, persist_args) = state
        .create_snapshot_async(&board_id, label, is_auto.unwrap_or(false))
        .await?;
    if let Some((board_dir, meta, document, doc)) = persist_args {
        state.schedule_persist(board_id.clone(), board_dir, meta, document, doc);
        state.schedule_sync_linked_fsd(board_id.clone(), Some(app.clone()));
    }
    if let Some(room_state) = app.try_state::<P2pRoomState>() {
        let upserted: Vec<_> = room_record.into_iter().collect();
        if !upserted.is_empty() || !pruned_ids.is_empty() {
            let committed = commands::p2p::broadcast_snapshot_changes(
                room_state.inner().clone(),
                board_id.clone(),
                upserted,
                pruned_ids,
            )
            .await;
            if !committed {
                state.mark_board_dirty_offline(&board_id, true).await;
            }
        }
    }
    Ok(summary)
}

#[tauri::command]
async fn restore_snapshot(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    board_id: String,
    snapshot_id: String,
) -> Result<fsd_contract::BoardSnapshot, String> {
    if let Some(room_state) = app.try_state::<P2pRoomState>() {
        room_state.ensure_can_edit(&board_id).await?;
    }
    let (snapshot, delta, backup_room_record, persist_args) = state
        .restore_snapshot_async(&board_id, &snapshot_id)
        .await?;
    if let Some((board_dir, meta, document, doc)) = persist_args {
        let _ = app.emit(&format!("fsd://board/{board_id}/delta"), &delta);
        state.schedule_persist(board_id.clone(), board_dir, meta, document, doc);
        state.schedule_sync_linked_fsd(board_id.clone(), Some(app.clone()));
        if let Some(room_state) = app.try_state::<P2pRoomState>() {
            let room_state = room_state.inner().clone();
            // Commit mốc dự phòng trước khi broadcast_board_delta_and_ack gỡ cờ dirty_offline.
            let backup_committed = if let Some(backup) = backup_room_record {
                commands::p2p::broadcast_snapshot_changes(
                    room_state.clone(),
                    board_id.clone(),
                    vec![backup],
                    Vec::new(),
                )
                .await
            } else {
                true
            };
            let ack_state = if backup_committed {
                Some(state.inner().clone())
            } else {
                None
            };
            commands::p2p::broadcast_board_delta_and_ack(room_state, ack_state, board_id, delta)
                .await;
        }
    }
    Ok(snapshot)
}

#[tauri::command]
async fn delete_snapshot(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    board_id: String,
    snapshot_id: String,
) -> Result<(), String> {
    if let Some(room_state) = app.try_state::<P2pRoomState>() {
        room_state.ensure_can_edit(&board_id).await?;
    }
    if let Some((board_dir, meta, document, doc)) = state
        .delete_snapshot_async(&board_id, &snapshot_id)
        .await?
    {
        state.schedule_persist(board_id.clone(), board_dir, meta, document, doc);
        state.schedule_sync_linked_fsd(board_id.clone(), Some(app.clone()));
        if let Some(room_state) = app.try_state::<P2pRoomState>() {
            let committed = commands::p2p::broadcast_snapshot_changes(
                room_state.inner().clone(),
                board_id.clone(),
                Vec::new(),
                vec![snapshot_id],
            )
            .await;
            if !committed {
                state.mark_board_dirty_offline(&board_id, true).await;
            }
        }
    }
    Ok(())
}

#[tauri::command]
fn window_minimize(window: tauri::Window) {
    let _ = window.minimize();
}

#[tauri::command]
fn window_toggle_maximize(window: tauri::Window) -> bool {
    let next = !window.is_maximized().unwrap_or(false);
    if next {
        let _ = window.maximize();
    } else {
        let _ = window.unmaximize();
    }
    window.is_maximized().unwrap_or(next)
}

#[tauri::command]
fn window_is_maximized(window: tauri::Window) -> bool {
    window.is_maximized().unwrap_or(false)
}

#[tauri::command]
fn window_close(window: tauri::Window) {
    let _ = window.close();
}

#[tauri::command]
fn window_start_dragging(window: tauri::Window) {
    let _ = window.start_dragging();
}

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct McpServerInfo {
    bridge_active: bool,
    binary_path: String,
    binary_exists: bool,
    data_root: String,
    socket_path: String,
    transport: &'static str,
    platform: &'static str,
}

fn resolve_mcp_binary_path() -> (PathBuf, bool) {
    let bin_name = if cfg!(windows) {
        "fsd-mcp.exe"
    } else {
        "fsd-mcp"
    };
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let sibling = dir.join(bin_name);
            if sibling.exists() {
                return (sibling, true);
            }
        }
    }
    #[cfg(debug_assertions)]
    {
        let dev_bin = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("target")
            .join("debug")
            .join(bin_name);
        if dev_bin.exists() {
            return (dev_bin, true);
        }
        (dev_bin, false)
    }
    #[cfg(not(debug_assertions))]
    {
        let fallback = std::env::current_exe()
            .ok()
            .and_then(|exe| exe.parent().map(|d| d.join(bin_name)))
            .unwrap_or_else(|| PathBuf::from(bin_name));
        let exists = fallback.exists();
        (fallback, exists)
    }
}

#[tauri::command]
fn get_mcp_server_info(state: tauri::State<'_, AppState>) -> McpServerInfo {
    let data_root = state.local_storage_root();
    let socket_path = mcp_bridge::bridge_socket_path(&data_root);
    let (binary_path, binary_exists) = resolve_mcp_binary_path();
    let platform = if cfg!(target_os = "macos") {
        "macos"
    } else if cfg!(target_os = "windows") {
        "windows"
    } else {
        "linux"
    };
    McpServerInfo {
        bridge_active: mcp_bridge::is_bridge_active(),
        binary_path: binary_path.to_string_lossy().into_owned(),
        binary_exists,
        data_root: data_root.to_string_lossy().into_owned(),
        socket_path: socket_path.to_string_lossy().into_owned(),
        transport: "stdio",
        platform,
    }
}

#[cfg(target_os = "macos")]
fn find_check_menuitem_in_submenu<R: tauri::Runtime>(
    submenu: &tauri::menu::Submenu<R>,
    id: &str,
) -> Option<CheckMenuItem<R>> {
    if let Some(item) = submenu.get(id) {
        if let Some(check) = item.as_check_menuitem() {
            return Some(check.clone());
        }
    }
    if let Ok(items) = submenu.items() {
        for entry in items {
            if let Some(nested) = entry.as_submenu() {
                if let Some(found) = find_check_menuitem_in_submenu(nested, id) {
                    return Some(found);
                }
            }
        }
    }
    None
}

#[cfg(target_os = "macos")]
fn set_check_menu_item(app: &tauri::AppHandle, id: &str, checked: bool) {
    if let Some(menu) = app.menu() {
        if let Ok(items) = menu.items() {
            for entry in items {
                if let Some(sub) = entry.as_submenu() {
                    if let Some(check) = find_check_menuitem_in_submenu(sub, id) {
                        let _ = check.set_checked(checked);
                        break;
                    }
                }
            }
        }
    }
}

#[tauri::command]
fn sync_locale_menu(app: tauri::AppHandle, locale: String) {
    #[cfg(target_os = "macos")]
    {
        let is_vi = locale == "vi";
        let is_en = locale == "en";
        set_check_menu_item(&app, "lang_vi", is_vi);
        set_check_menu_item(&app, "lang_en", is_en);
    }
    #[cfg(not(target_os = "macos"))]
    let _ = (app, locale);
}

#[tauri::command]
fn sync_theme_menu(app: tauri::AppHandle, is_dark: bool) {
    #[cfg(target_os = "macos")]
    set_check_menu_item(&app, "view_dark_mode", is_dark);
    #[cfg(not(target_os = "macos"))]
    let _ = (app, is_dark);
}

#[tauri::command]
fn sync_grid_menu(app: tauri::AppHandle, visible: bool) {
    #[cfg(target_os = "macos")]
    set_check_menu_item(&app, "view_grid", visible);
    #[cfg(not(target_os = "macos"))]
    let _ = (app, visible);
}

#[tauri::command]
fn sync_ruler_menu(app: tauri::AppHandle, visible: bool) {
    #[cfg(target_os = "macos")]
    set_check_menu_item(&app, "view_ruler", visible);
    #[cfg(not(target_os = "macos"))]
    let _ = (app, visible);
}

#[tauri::command]
fn sync_quickbar_menu(app: tauri::AppHandle, visible: bool) {
    #[cfg(target_os = "macos")]
    set_check_menu_item(&app, "view_quickbar", visible);
    #[cfg(not(target_os = "macos"))]
    let _ = (app, visible);
}

#[tauri::command]
fn sync_minimap_menu(app: tauri::AppHandle, visible: bool) {
    #[cfg(target_os = "macos")]
    set_check_menu_item(&app, "view_minimap", visible);
    #[cfg(not(target_os = "macos"))]
    let _ = (app, visible);
}

#[cfg(target_os = "macos")]
fn build_app_menu<R: tauri::Runtime>(app: &tauri::AppHandle<R>) -> tauri::Result<Menu<R>> {
    let file_new = MenuItem::with_id(app, "file_new", "New", true, Some("CmdOrCtrl+N"))?;
    let file_open = MenuItem::with_id(app, "file_open", "Open…", true, Some("CmdOrCtrl+O"))?;
    let file_save = MenuItem::with_id(app, "file_save", "Save", true, Some("CmdOrCtrl+S"))?;
    let file_save_as = MenuItem::with_id(
        app,
        "file_save_as",
        "Save As…",
        true,
        Some("CmdOrCtrl+Shift+S"),
    )?;
    let file_export = MenuItem::with_id(app, "file_export", "Export…", true, Some("CmdOrCtrl+E"))?;
    let file_close =
        MenuItem::with_id(app, "file_close", "Close Board", true, Some("CmdOrCtrl+W"))?;
    let file_menu = Submenu::with_items(
        app,
        "File",
        true,
        &[
            &file_new,
            &PredefinedMenuItem::separator(app)?,
            &file_open,
            &PredefinedMenuItem::separator(app)?,
            &file_save,
            &file_save_as,
            &file_export,
            &PredefinedMenuItem::separator(app)?,
            &file_close,
            &PredefinedMenuItem::close_window(app, Some("Close Window"))?,
        ],
    )?;

    let settings_shortcuts = MenuItem::with_id(
        app,
        "settings_shortcuts",
        "Keyboard Shortcuts…",
        true,
        Some("CmdOrCtrl+/"),
    )?;
    let settings_menu = Submenu::with_items(app, "Settings", true, &[&settings_shortcuts])?;

    let view_grid = CheckMenuItem::with_id(app, "view_grid", "Grid", true, false, None::<&str>)?;
    let view_ruler = CheckMenuItem::with_id(app, "view_ruler", "Ruler", true, false, None::<&str>)?;
    let view_quickbar =
        CheckMenuItem::with_id(app, "view_quickbar", "Quick Bar", true, true, None::<&str>)?;
    let view_minimap =
        CheckMenuItem::with_id(app, "view_minimap", "Minimap", true, true, None::<&str>)?;
    let view_dark_mode =
        CheckMenuItem::with_id(app, "view_dark_mode", "Dark Mode", true, false, None::<&str>)?;
    let view_menu = Submenu::with_items(
        app,
        "View",
        true,
        &[
            &view_grid,
            &view_ruler,
            &view_quickbar,
            &view_minimap,
            &view_dark_mode,
        ],
    )?;

    let lang_vi = CheckMenuItem::with_id(app, "lang_vi", "Tiếng Việt", true, false, None::<&str>)?;
    let lang_en = CheckMenuItem::with_id(app, "lang_en", "English", true, false, None::<&str>)?;
    let lang_menu = Submenu::with_items(app, "Language", true, &[&lang_vi, &lang_en])?;
    let pref_mcp = MenuItem::with_id(app, "pref_mcp", "MCP Server…", true, None::<&str>)?;
    let preferences_menu = Submenu::with_items(app, "Preferences", true, &[&lang_menu, &pref_mcp])?;

    let app_menu = Submenu::with_items(
        app,
        "FSD",
        true,
        &[
            &PredefinedMenuItem::about(app, None, None)?,
            &PredefinedMenuItem::separator(app)?,
            &PredefinedMenuItem::hide(app, None)?,
            &PredefinedMenuItem::hide_others(app, None)?,
            &PredefinedMenuItem::show_all(app, None)?,
            &PredefinedMenuItem::separator(app)?,
            &PredefinedMenuItem::quit(app, None)?,
        ],
    )?;
    let edit_menu = Submenu::with_items(
        app,
        "Edit",
        true,
        &[
            &PredefinedMenuItem::undo(app, None)?,
            &PredefinedMenuItem::redo(app, None)?,
            &PredefinedMenuItem::separator(app)?,
            &PredefinedMenuItem::cut(app, None)?,
            &PredefinedMenuItem::copy(app, None)?,
            &PredefinedMenuItem::paste(app, None)?,
            &PredefinedMenuItem::select_all(app, None)?,
        ],
    )?;

    Menu::with_items(
        app,
        &[
            &app_menu,
            &file_menu,
            &edit_menu,
            &settings_menu,
            &view_menu,
            &preferences_menu,
        ],
    )
}

#[derive(Clone, serde::Serialize)]
struct FileDropEvent {
    kind: &'static str,
    paths: Vec<String>,
}

pub fn run() {
    let builder = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_updater::Builder::new().build());
    #[cfg(target_os = "macos")]
    let builder = builder.menu(build_app_menu);

    let app = builder
        .manage(std::sync::atomic::AtomicBool::new(false))
        .on_window_event(|window, event| {
            #[cfg(target_os = "macos")]
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                let exiting = window
                    .try_state::<std::sync::atomic::AtomicBool>()
                    .is_some_and(|flag| flag.load(std::sync::atomic::Ordering::SeqCst));
                if !exiting {
                    api.prevent_close();
                    let _ = window.hide();
                    return;
                }
            }
            if let tauri::WindowEvent::DragDrop(drag_event) = event {
                let payload = match drag_event {
                    tauri::DragDropEvent::Enter { paths, .. } => Some(FileDropEvent {
                        kind: "enter",
                        paths: paths
                            .iter()
                            .map(|p| p.to_string_lossy().into_owned())
                            .collect(),
                    }),
                    tauri::DragDropEvent::Drop { paths, .. } => Some(FileDropEvent {
                        kind: "drop",
                        paths: paths
                            .iter()
                            .map(|p| p.to_string_lossy().into_owned())
                            .collect(),
                    }),
                    tauri::DragDropEvent::Leave => Some(FileDropEvent {
                        kind: "leave",
                        paths: Vec::new(),
                    }),
                    _ => None,
                };
                if let Some(payload) = payload {
                    fsd_core::utils::log_info(&format!(
                        "[drag-drop] window={} kind={} paths={:?}",
                        window.label(),
                        payload.kind,
                        payload.paths
                    ));
                    if let Err(err) = window.emit("fsd://file-drop", payload) {
                        fsd_core::utils::log_error(&format!(
                            "[drag-drop] emit fsd://file-drop thất bại: {err}"
                        ));
                    }
                }
            }
        })
        .on_menu_event(|app, event| {
            let action = match event.id().as_ref() {
                "file_new" => Some("new"),
                "file_open" => Some("open"),
                "file_save" => Some("save"),
                "file_save_as" => Some("save_as"),
                "file_export" => Some("export"),
                "file_close" => Some("close"),
                "settings_shortcuts" => Some("shortcuts"),
                "view_grid" => Some("toggle_grid"),
                "view_ruler" => Some("toggle_ruler"),
                "view_quickbar" => Some("toggle_quickbar"),
                "view_minimap" => Some("toggle_minimap"),
                "view_dark_mode" => Some("toggle_theme"),
                "pref_mcp" => Some("mcp"),
                "lang_vi" => Some("locale_vi"),
                "lang_en" => Some("locale_en"),
                _ => None,
            };
            if let Some(action) = action {
                let _ = app.emit("fsd://menu/file", action);
            }
        })
        .setup(|app| {
            if let Some(window) = app.get_webview_window("main") {
                #[cfg(not(target_os = "macos"))]
                {
                    let _ = window.set_decorations(false);
                    let _ = window.set_shadow(true);
                }
                if let Ok(title) = std::env::var("FSD_WINDOW_TITLE") {
                    let trimmed = title.trim();
                    if !trimmed.is_empty() {
                        let _ = window.set_title(trimmed);
                    }
                }
            }
            let data_root = std::env::var("FSD_DATA_ROOT")
                .ok()
                .map(|raw| raw.trim().to_string())
                .filter(|raw| !raw.is_empty())
                .map(PathBuf::from)
                .unwrap_or_else(|| {
                    app.path()
                        .app_data_dir()
                        .unwrap_or_else(|_| PathBuf::from(".fsd-data"))
                });
            if let Err(err) = fsd_core::utils::init_file_logger(
                &data_root.join("logs"),
                fsd_core::utils::DEFAULT_MAX_LOG_BYTES,
                fsd_core::utils::DEFAULT_MAX_BACKUP_FILES,
            ) {
                eprintln!("[logger] không khởi tạo được file log: {err}");
            }
            let app_state = AppState::new(data_root.clone());
            app.manage(app_state.clone());
            app_state.spawn_linked_fsd_watcher(app.handle().clone());
            let room_state = P2pRoomState::with_data_root(&data_root);
            app.manage(room_state.clone());
            mcp_bridge::spawn_mcp_bridge(app.handle().clone(), app_state.clone(), room_state.clone());
            let core_root = data_root.join("p2p");
            let handle = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                let secret_key = match fsd_core::core::FSDCore::load_or_create_secret_key(&core_root) {
                    Ok(key) => Some(key),
                    Err(err) => {
                        fsd_core::utils::log_error(&format!(
                            "[p2p] không tải được secret.key ({err}); bỏ qua khởi tạo để tránh đổi EndpointId."
                        ));
                        return;
                    }
                };
                match fsd_core::core::FSDCore::init(secret_key, core_root).await {
                    Ok(core) => {
                        let arc = std::sync::Arc::new(core);
                        room_state.set_core(arc.clone()).await;
                        handle.manage(arc);
                        room_state.restore_persisted_rooms(handle, app_state).await;
                    }
                    Err(err) => {
                        fsd_core::utils::log_error(&format!(
                            "[p2p] khởi tạo FSDCore thất bại: {err}"
                        ));
                    }
                }
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            add_board_asset,
            read_board_asset,
            list_boards,
            open_board,
            rename_board,
            delete_board,
            dispatch_command,
            dispatch_command_delta,
            get_undo_redo_state,
            undo_board,
            redo_board,
            list_snapshots,
            create_snapshot,
            restore_snapshot,
            delete_snapshot,
            get_linked_fsd_path,
            pick_save_fsd_path,
            pick_open_fsd_path,
            export_fsd_archive,
            open_fsd_archive,
            pick_save_png_path,
            pick_export_folder,
            save_png_file,
            save_png_batch,
            create_p2p_invite,
            join_p2p_room,
            update_p2p_cursor,
            get_p2p_room_state,
            set_p2p_room_active,
            set_p2p_peer_role,
            kick_p2p_peer,
            sync_p2p_tabs,
            close_p2p_room,
            get_merge_conflicts,
            resolve_merge_conflicts,
            get_storage_warnings,
            dismiss_storage_warning,
            window_minimize,
            window_toggle_maximize,
            window_is_maximized,
            window_close,
            window_start_dragging,
            get_mcp_server_info,
            sync_theme_menu,
            sync_grid_menu,
            sync_ruler_menu,
            sync_quickbar_menu,
            sync_minimap_menu,
            sync_locale_menu
        ])
        .build(tauri::generate_context!());
    match app {
        Ok(built) => {
            built.run(|app_handle, event| {
                #[cfg(target_os = "macos")]
                if matches!(
                    event,
                    tauri::RunEvent::ExitRequested { .. } | tauri::RunEvent::Exit
                ) {
                    if let Some(flag) = app_handle.try_state::<std::sync::atomic::AtomicBool>() {
                        flag.store(true, std::sync::atomic::Ordering::SeqCst);
                    }
                }
                #[cfg(target_os = "macos")]
                if let tauri::RunEvent::Reopen { has_visible_windows, .. } = event {
                    if !has_visible_windows {
                        if let Some(window) = app_handle.get_webview_window("main") {
                            let _ = window.show();
                            let _ = window.set_focus();
                        }
                    }
                }
                if matches!(event, tauri::RunEvent::Exit) {
                    if let Some(app_state) = app_handle.try_state::<AppState>() {
                        app_state.flush_all_sync();
                    }
                    if let Some(core) = app_handle.try_state::<std::sync::Arc<fsd_core::core::FSDCore>>() {
                        let core = core.inner().clone();
                        tauri::async_runtime::block_on(async move {
                            let _ = tokio::time::timeout(
                                std::time::Duration::from_secs(2),
                                core.shutdown(),
                            )
                            .await;
                        });
                    }
                }
            });
        }
        Err(err) => {
            eprintln!("Failed to run Tauri application: {err}");
        }
    }
}
