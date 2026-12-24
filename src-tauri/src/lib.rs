use std::path::PathBuf;
use tauri::Manager;

mod commands;

pub use commands::fsd::{export_fsd_archive, open_fsd_archive, AppState, FsdBundle, StoredBoardRecord};
pub use commands::p2p::{
    create_p2p_invite, get_p2p_room_state, join_p2p_room, set_p2p_peer_role, update_p2p_cursor,
    P2pRoomState, RoomPeerPresence, RoomShareState,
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

pub fn dispatch_command_with_persist(
    app: &tauri::AppHandle,
    state: &AppState,
    board_id: String,
    command: fsd_contract::BoardCommand,
) -> Result<fsd_contract::BoardSnapshot, String> {
    let snapshot = state.dispatch_command_sync(&board_id, command)?;
    // Nhả write lock trước khi clone LoroDoc và spawn ghi đĩa bất đồng bộ.
    if let Ok(guard) = state.boards.try_read() {
        if let Some(record) = guard.get(&board_id) {
            commands::fsd::schedule_persist_board(
                app,
                board_id,
                record.board_dir.clone(),
                record.doc.clone(),
            );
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

pub fn run() {
    let app = tauri::Builder::default()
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
            dispatch_command,
            export_fsd_archive,
            open_fsd_archive,
            create_p2p_invite,
            join_p2p_room,
            update_p2p_cursor,
            get_p2p_room_state,
            set_p2p_peer_role
        ])
        .run(tauri::generate_context!());
    if let Err(err) = app {
        eprintln!("Failed to run Tauri application: {err}");
    }
}
