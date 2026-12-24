mod commands;

pub fn list_boards_impl() -> Result<Vec<fsd_contract::BoardMeta>, String> {
    Ok(Vec::new())
}

pub fn open_board_impl(board_id: String) -> Result<fsd_contract::BoardSnapshot, String> {
    Err(format!("Board not found: {board_id}"))
}

pub fn dispatch_command_impl(
    board_id: String,
    _command: fsd_contract::BoardCommand,
) -> Result<fsd_contract::BoardSnapshot, String> {
    Err(format!("Board not found: {board_id}"))
}

#[tauri::command]
fn list_boards() -> Result<Vec<fsd_contract::BoardMeta>, String> {
    list_boards_impl()
}

#[tauri::command]
fn open_board(board_id: String) -> Result<fsd_contract::BoardSnapshot, String> {
    open_board_impl(board_id)
}

#[tauri::command]
fn dispatch_command(
    board_id: String,
    command: fsd_contract::BoardCommand,
) -> Result<fsd_contract::BoardSnapshot, String> {
    dispatch_command_impl(board_id, command)
}

pub fn run() {
    let app = tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            list_boards,
            open_board,
            dispatch_command
        ])
        .run(tauri::generate_context!());
    if let Err(err) = app {
        eprintln!("Failed to run Tauri application: {err}");
    }
}
