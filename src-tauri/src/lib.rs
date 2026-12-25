#![recursion_limit = "256"]

use std::path::PathBuf;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem, Submenu};
use tauri::{Emitter, Manager};

mod commands;

pub use commands::fsd::{export_fsd_archive, open_fsd_archive, AppState, FsdBundle, StoredBoardRecord};
pub use commands::p2p::{
    close_p2p_room, create_p2p_invite, get_p2p_room_state, join_p2p_room, set_p2p_peer_role,
    update_p2p_cursor, P2pRoomState, RoomPeerPresence, RoomShareState,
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

#[tauri::command]
fn list_boards(state: tauri::State<'_, AppState>) -> Result<Vec<fsd_contract::BoardMeta>, String> {
    list_boards_impl(&state)
}

#[tauri::command]
fn open_board(
    state: tauri::State<'_, AppState>,
    board_id: String,
) -> Result<fsd_contract::BoardSnapshot, String> {
    open_board_impl(&state, board_id)
}

#[tauri::command]
fn rename_board(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    board_id: String,
    title: String,
) -> Result<fsd_contract::BoardMeta, String> {
    let meta = state.rename_board_sync(&board_id, &title)?;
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
fn delete_board(state: tauri::State<'_, AppState>, board_id: String) -> Result<(), String> {
    state.delete_board_sync(&board_id)
}

pub fn dispatch_command_with_persist(
    app: &tauri::AppHandle,
    state: &AppState,
    board_id: String,
    command: fsd_contract::BoardCommand,
) -> Result<fsd_contract::BoardSnapshot, String> {
    let (snapshot, delta) = state.dispatch_command_with_delta(&board_id, command)?;
    let has_changes =
        !delta.added.is_empty() || !delta.updated.is_empty() || !delta.removed_ids.is_empty();
    // Nhả write lock trước khi phát delta và clone LoroDoc để ghi đĩa bất đồng bộ.
    if has_changes {
        let _ = app.emit(&format!("fsd://board/{board_id}/delta"), &delta);
        if let Ok(guard) = state.boards.try_read() {
            if let Some(record) = guard.get(&board_id) {
                commands::fsd::schedule_persist_board(
                    board_id.clone(),
                    record.board_dir.clone(),
                    record.meta.clone(),
                    record.document.clone(),
                    record.doc.clone(),
                );
            }
        }
        if let Some(room_state) = app.try_state::<P2pRoomState>() {
            let room_state = room_state.inner().clone();
            tauri::async_runtime::spawn(async move {
                commands::p2p::broadcast_board_delta(room_state, board_id, delta).await;
            });
        }
    }
    Ok(snapshot)
}

#[tauri::command]
fn dispatch_command(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    board_id: String,
    command: fsd_contract::BoardCommand,
) -> Result<fsd_contract::BoardSnapshot, String> {
    dispatch_command_with_persist(&app, &state, board_id, command)
}

fn build_app_menu<R: tauri::Runtime>(app: &tauri::AppHandle<R>) -> tauri::Result<Menu<R>> {
    let file_new = MenuItem::with_id(app, "file_new", "New", true, Some("CmdOrCtrl+N"))?;
    let file_open = MenuItem::with_id(app, "file_open", "Open...", true, Some("CmdOrCtrl+O"))?;
    let file_save = MenuItem::with_id(app, "file_save", "Save", true, Some("CmdOrCtrl+S"))?;
    let file_close = MenuItem::with_id(app, "file_close", "Close Board", true, Some("CmdOrCtrl+W"))?;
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
            &PredefinedMenuItem::separator(app)?,
            &file_close,
            &PredefinedMenuItem::close_window(app, Some("Close Window"))?,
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

    #[cfg(target_os = "macos")]
    {
        let app_menu = Submenu::with_items(
            app,
            "DrawTeam",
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
        Menu::with_items(app, &[&app_menu, &file_menu, &edit_menu])
    }

    #[cfg(not(target_os = "macos"))]
    {
        Menu::with_items(app, &[&file_menu, &edit_menu])
    }
}

pub fn run() {
    let app = tauri::Builder::default()
        .menu(build_app_menu)
        .on_menu_event(|app, event| {
            let action = match event.id().as_ref() {
                "file_new" => Some("new"),
                "file_open" => Some("open"),
                "file_save" => Some("save"),
                "file_close" => Some("close"),
                _ => None,
            };
            if let Some(action) = action {
                let _ = app.emit("fsd://menu/file", action);
            }
        })
        .setup(|app| {
            let data_root = app
                .path()
                .app_data_dir()
                .unwrap_or_else(|_| PathBuf::from(".fsd-data"));
            app.manage(AppState::new(data_root.clone()));
            app.manage(P2pRoomState::default());
            let core_root = data_root.join("p2p");
            let handle = app.handle().clone();
            let room_state = app.state::<P2pRoomState>().inner().clone();
            tauri::async_runtime::spawn(async move {
                match fsd_core::core::FSDCore::init(None, core_root).await {
                    Ok(core) => {
                        let arc = std::sync::Arc::new(core);
                        room_state.set_core(arc.clone()).await;
                        handle.manage(arc);
                    }
                    Err(err) => {
                        eprintln!("[p2p] khởi tạo FSDCore thất bại: {err}");
                    }
                }
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            list_boards,
            open_board,
            rename_board,
            delete_board,
            dispatch_command,
            export_fsd_archive,
            open_fsd_archive,
            create_p2p_invite,
            join_p2p_room,
            update_p2p_cursor,
            get_p2p_room_state,
            set_p2p_peer_role,
            close_p2p_room
        ])
        .run(tauri::generate_context!());
    if let Err(err) = app {
        eprintln!("Failed to run Tauri application: {err}");
    }
}
