use std::path::PathBuf;

use drawteam_fsd_lib::mcp::McpServer;
use drawteam_fsd_lib::{AppState, P2pRoomState};

fn default_data_root() -> PathBuf {
    if let Ok(raw) = std::env::var("FSD_DATA_ROOT") {
        let trimmed = raw.trim();
        if !trimmed.is_empty() {
            return PathBuf::from(trimmed);
        }
    }

    #[cfg(target_os = "macos")]
    if let Ok(home) = std::env::var("HOME") {
        return PathBuf::from(home)
            .join("Library")
            .join("Application Support")
            .join("com.drawteam.fsd");
    }

    #[cfg(target_os = "windows")]
    if let Ok(appdata) = std::env::var("APPDATA") {
        return PathBuf::from(appdata).join("com.drawteam.fsd");
    }

    PathBuf::from(".fsd-data")
}

fn parse_args() -> Result<(PathBuf, Option<String>), String> {
    let mut data_root = default_data_root();
    let mut scoped_board_id = std::env::var("FSD_BOARD_ID")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());

    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--data-root" => {
                let value = args
                    .next()
                    .ok_or_else(|| "Missing value for --data-root".to_string())?;
                data_root = PathBuf::from(value);
            }
            "--board-id" => {
                let value = args
                    .next()
                    .ok_or_else(|| "Missing value for --board-id".to_string())?;
                scoped_board_id = Some(value);
            }
            "--help" | "-h" => {
                eprintln!(
                    "Usage: fsd-mcp [--data-root <path>] [--board-id <id>]\n\
                     Environment: FSD_DATA_ROOT, FSD_BOARD_ID"
                );
                std::process::exit(0);
            }
            other => {
                return Err(format!(
                    "Unknown argument '{other}'. Use --help for usage."
                ));
            }
        }
    }

    Ok((data_root, scoped_board_id))
}

#[tokio::main]
async fn main() {
    let (data_root, scoped_board_id) = match parse_args() {
        Ok(parsed) => parsed,
        Err(err) => {
            eprintln!("[fsd-mcp] {err}");
            std::process::exit(2);
        }
    };

    match drawteam_fsd_lib::mcp_bridge::try_proxy_stdio_to_bridge(
        &data_root,
        scoped_board_id.as_deref(),
    )
    .await
    {
        Ok(true) => return,
        Ok(false) => {}
        Err(err) => {
            eprintln!("[fsd-mcp] bridge error: {err}");
            std::process::exit(1);
        }
    }

    let app_state = AppState::new(data_root.clone());
    let room_state = P2pRoomState::with_data_root(&data_root);
    let server = match McpServer::new(app_state, room_state, scoped_board_id) {
        Ok(server) => server,
        Err(err) => {
            eprintln!("[fsd-mcp] {err}");
            std::process::exit(2);
        }
    };

    if let Err(err) = server.run_stdio().await {
        eprintln!("[fsd-mcp] stdio error: {err}");
        std::process::exit(1);
    }
}
