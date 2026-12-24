use std::path::PathBuf;
use tauri::Manager;

mod commands;

pub use commands::fsd::{export_fsd_archive, open_fsd_archive, AppState, FsdBundle, StoredBoardRecord};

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
fn dispatch_command(
    state: tauri::State<'_, AppState>,
    board_id: String,
    command: fsd_contract::BoardCommand,
) -> Result<fsd_contract::BoardSnapshot, String> {
    dispatch_command_impl(&state, board_id, command)
}

pub fn run() {
    let app = tauri::Builder::default()
        .setup(|app| {
            let data_root = app
                .path()
                .app_data_dir()
                .unwrap_or_else(|_| PathBuf::from(".fsd-data"));
            app.manage(AppState::new(data_root));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            list_boards,
            open_board,
            dispatch_command,
            export_fsd_archive,
            open_fsd_archive
        ])
        .run(tauri::generate_context!());
    if let Err(err) = app {
        eprintln!("Failed to run Tauri application: {err}");
    }
}
