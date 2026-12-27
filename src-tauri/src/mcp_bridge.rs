use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};

use crate::commands::fsd::AppState;
use crate::commands::p2p::P2pRoomState;
use crate::mcp::McpServer;

pub const MCP_BRIDGE_SOCKET_FILE: &str = "mcp-bridge.sock";
#[cfg(unix)]
const MAX_UNIX_SOCKET_PATH_BYTES: usize = 95;
static BRIDGE_ACTIVE: AtomicBool = AtomicBool::new(false);

pub fn is_bridge_active() -> bool {
    BRIDGE_ACTIVE.load(Ordering::Relaxed)
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct BridgeEnvelope {
    fsd_bridge: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    scoped_board_id: Option<String>,
    request: Value,
}

fn data_root_hash(data_root: &Path) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    data_root.to_string_lossy().hash(&mut hasher);
    hasher.finish()
}

/// Returns the local Unix domain socket path for the running app's MCP bridge.
/// Falls back to a short per-user directory when `data_root` would exceed the
/// OS `sun_path` limit (104 bytes on macOS).
#[cfg(unix)]
pub fn bridge_socket_path(data_root: &Path) -> PathBuf {
    let direct = data_root.join(MCP_BRIDGE_SOCKET_FILE);
    if direct.as_os_str().len() <= MAX_UNIX_SOCKET_PATH_BYTES {
        return direct;
    }
    let hash = data_root_hash(data_root);
    let user = std::env::var("USER").unwrap_or_else(|_| "user".to_string());
    let safe_user: String = user
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
        .take(16)
        .collect();
    let tag = if safe_user.is_empty() {
        "user"
    } else {
        &safe_user
    };
    PathBuf::from("/tmp")
        .join(format!("fsd-mcp-{tag}"))
        .join(format!("{hash:016x}.sock"))
}

#[cfg(not(unix))]
pub fn bridge_socket_path(data_root: &Path) -> PathBuf {
    data_root.join(MCP_BRIDGE_SOCKET_FILE)
}

#[cfg(windows)]
fn bridge_pipe_name(data_root: &Path) -> String {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    data_root.to_string_lossy().hash(&mut hasher);
    format!(r"\\.\pipe\drawteam-fsd-mcp-{:016x}", hasher.finish())
}

async fn handle_bridge_line(
    line: &str,
    app_state: &AppState,
    room_state: &P2pRoomState,
    app_handle: Option<&tauri::AppHandle>,
) -> Option<String> {
    let trimmed = line.trim();
    if trimmed.is_empty() {
        return None;
    }

    let (scoped_board_id, raw_request) =
        match serde_json::from_str::<BridgeEnvelope>(trimmed) {
            Ok(env) if env.fsd_bridge => {
                let raw = serde_json::to_string(&env.request).ok()?;
                (env.scoped_board_id, raw)
            }
            _ => (None, trimmed.to_string()),
        };

    let server = match McpServer::new(app_state.clone(), room_state.clone(), scoped_board_id) {
        Ok(s) => match app_handle {
            Some(handle) => s.with_app_handle(handle.clone()),
            None => s,
        },
        Err(err) => {
            let err_json = json!({
                "jsonrpc": "2.0",
                "id": Value::Null,
                "error": { "code": -32602, "message": err }
            });
            return serde_json::to_string(&err_json).ok();
        }
    };

    let response = server.handle_message(&raw_request).await?;
    serde_json::to_string(&response).ok()
}

async fn serve_connection<S>(
    stream: S,
    app_state: AppState,
    room_state: P2pRoomState,
    app_handle: Option<tauri::AppHandle>,
) where
    S: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin,
{
    let (read_half, mut write_half) = tokio::io::split(stream);
    let mut reader = BufReader::new(read_half);
    let mut line = String::new();
    loop {
        line.clear();
        let Ok(read) = reader.read_line(&mut line).await else {
            break;
        };
        if read == 0 {
            break;
        }
        if let Some(encoded) =
            handle_bridge_line(&line, &app_state, &room_state, app_handle.as_ref()).await
        {
            if write_half.write_all(encoded.as_bytes()).await.is_err() {
                break;
            }
            if write_half.write_all(b"\n").await.is_err() {
                break;
            }
            if write_half.flush().await.is_err() {
                break;
            }
        }
    }
}

/// Starts the local IPC bridge listener inside the running Tauri app.
/// Uses a Unix domain socket (`0600`) on macOS/Linux or a Named Pipe on Windows —
/// no TCP/HTTP/SSE listening port is opened (ADR-0003).
#[cfg(unix)]
pub fn spawn_mcp_bridge(
    app_handle: tauri::AppHandle,
    app_state: AppState,
    room_state: P2pRoomState,
) {
    let socket_path = bridge_socket_path(&app_state.local_storage_root());
    tauri::async_runtime::spawn(async move {
        if let Err(err) =
            run_unix_bridge_listener(&socket_path, app_state, room_state, Some(app_handle)).await
        {
            fsd_core::utils::log_warn(&format!(
                "[mcp-bridge] không mở được local socket ({}): {err}",
                socket_path.display()
            ));
        }
    });
}

#[cfg(unix)]
async fn run_unix_bridge_listener(
    socket_path: &Path,
    app_state: AppState,
    room_state: P2pRoomState,
    app_handle: Option<tauri::AppHandle>,
) -> std::io::Result<()> {
    use std::os::unix::fs::PermissionsExt;

    if let Some(parent) = socket_path.parent() {
        std::fs::create_dir_all(parent)?;
        if parent.starts_with("/tmp") {
            std::fs::set_permissions(parent, std::fs::Permissions::from_mode(0o700))?;
        }
    }
    if socket_path.exists() {
        let _ = std::fs::remove_file(socket_path);
    }
    let listener = tokio::net::UnixListener::bind(socket_path)?;
    std::fs::set_permissions(socket_path, std::fs::Permissions::from_mode(0o600))?;
    let track_active = app_handle.is_some();
    if track_active {
        BRIDGE_ACTIVE.store(true, Ordering::Relaxed);
    }

    loop {
        match listener.accept().await {
            Ok((stream, _)) => {
                let state = app_state.clone();
                let rooms = room_state.clone();
                let handle = app_handle.clone();
                tokio::spawn(serve_connection(stream, state, rooms, handle));
            }
            Err(err) => {
                fsd_core::utils::log_warn(&format!("[mcp-bridge] accept lỗi: {err}"));
            }
        }
    }
}

#[cfg(windows)]
pub fn spawn_mcp_bridge(
    app_handle: tauri::AppHandle,
    app_state: AppState,
    room_state: P2pRoomState,
) {
    use tokio::net::windows::named_pipe::ServerOptions;

    let pipe_name = bridge_pipe_name(&app_state.local_storage_root());
    tauri::async_runtime::spawn(async move {
        let mut first = true;
        loop {
            let server = match ServerOptions::new()
                .first_pipe_instance(first)
                .create(&pipe_name)
            {
                Ok(pipe) => pipe,
                Err(err) => {
                    fsd_core::utils::log_warn(&format!(
                        "[mcp-bridge] không mở được named pipe ({pipe_name}): {err}"
                    ));
                    return;
                }
            };
            first = false;
            BRIDGE_ACTIVE.store(true, Ordering::Relaxed);
            if server.connect().await.is_ok() {
                let state = app_state.clone();
                let rooms = room_state.clone();
                let handle = Some(app_handle.clone());
                tokio::spawn(serve_connection(server, state, rooms, handle));
            }
        }
    });
}

fn wrap_envelope(raw_line: &str, scoped_board_id: Option<&str>) -> Option<String> {
    let request: Value = serde_json::from_str(raw_line).ok()?;
    let env = BridgeEnvelope {
        fsd_bridge: true,
        scoped_board_id: scoped_board_id.map(ToOwned::to_owned),
        request,
    };
    serde_json::to_string(&env).ok()
}

async fn proxy_stream<S>(
    stream: S,
    scoped_board_id: Option<&str>,
) -> std::io::Result<()>
where
    S: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin,
{
    let (read_half, mut write_half) = tokio::io::split(stream);
    let mut bridge_reader = BufReader::new(read_half);
    let mut stdin_reader = BufReader::new(tokio::io::stdin());
    let mut stdout = tokio::io::stdout();
    let mut line = String::new();
    let mut reply = String::new();

    loop {
        line.clear();
        if stdin_reader.read_line(&mut line).await? == 0 {
            break;
        }
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let Some(encoded_req) = wrap_envelope(trimmed, scoped_board_id) else {
            let err_json = json!({
                "jsonrpc": "2.0",
                "id": Value::Null,
                "error": { "code": -32700, "message": "Parse error" }
            });
            let out = serde_json::to_string(&err_json)?;
            stdout.write_all(out.as_bytes()).await?;
            stdout.write_all(b"\n").await?;
            stdout.flush().await?;
            continue;
        };
        let expects_reply = serde_json::from_str::<Value>(trimmed)
            .ok()
            .and_then(|v| v.get("id").cloned())
            .is_some();

        write_half.write_all(encoded_req.as_bytes()).await?;
        write_half.write_all(b"\n").await?;
        write_half.flush().await?;

        if expects_reply {
            reply.clear();
            let read = bridge_reader.read_line(&mut reply).await?;
            if read == 0 {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::UnexpectedEof,
                    "MCP bridge disconnected",
                ));
            }
            stdout.write_all(reply.as_bytes()).await?;
            if !reply.ends_with('\n') {
                stdout.write_all(b"\n").await?;
            }
            stdout.flush().await?;
        }
    }
    Ok(())
}

/// Attempts to proxy stdio MCP traffic through the live Tauri desktop app bridge.
/// Returns `Ok(true)` if the bridge accepted and finished cleanly,
/// `Ok(false)` if no live desktop app bridge is reachable (caller should fall back standalone),
/// or `Err` if an active bridge session failed mid-stream.
#[cfg(unix)]
pub async fn try_proxy_stdio_to_bridge(
    data_root: &Path,
    scoped_board_id: Option<&str>,
) -> std::io::Result<bool> {
    let socket_path = bridge_socket_path(data_root);
    let Ok(stream) = tokio::net::UnixStream::connect(&socket_path).await else {
        return Ok(false);
    };
    proxy_stream(stream, scoped_board_id).await?;
    Ok(true)
}

#[cfg(windows)]
pub async fn try_proxy_stdio_to_bridge(
    data_root: &Path,
    scoped_board_id: Option<&str>,
) -> std::io::Result<bool> {
    use tokio::net::windows::named_pipe::ClientOptions;

    let pipe_name = bridge_pipe_name(data_root);
    let Ok(client) = ClientOptions::new().open(&pipe_name) else {
        return Ok(false);
    };
    proxy_stream(client, scoped_board_id).await?;
    Ok(true)
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use crate::commands::fsd::persist_board_files;
    use fsd_contract::{BoardDocument, BoardMeta, CURRENT_SCHEMA_VERSION};
    use std::os::unix::fs::PermissionsExt;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[tokio::test]
    async fn unix_bridge_enforces_0600_and_preserves_scope() {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = std::env::temp_dir().join(format!("fsd-mb-{nanos}"));
        std::fs::create_dir_all(root.join("boards/a")).unwrap();
        std::fs::create_dir_all(root.join("boards/b")).unwrap();
        for (id, title) in [("a", "Board A"), ("b", "Board B")] {
            let meta = BoardMeta {
                id: id.to_string(),
                title: title.to_string(),
                schema_version: CURRENT_SCHEMA_VERSION,
                app_version: "0.1.0".to_string(),
                created_at: "2026-12-27T00:00:00Z".to_string(),
                updated_at: "2026-12-27T00:00:00Z".to_string(),
            };
            let doc = BoardDocument {
                nodes: Vec::new(),
                snapshots: Vec::new(),
                tabs: None,
                active_tab_id: None,
            };
            persist_board_files(&root.join("boards").join(id), &meta, &doc).unwrap();
        }

        let socket_path = bridge_socket_path(&root);
        let app_state = AppState::new(root.clone());
        let room_state = P2pRoomState::with_data_root(&root);
        let listener_task = tokio::spawn({
            let path = socket_path.clone();
            async move { run_unix_bridge_listener(&path, app_state, room_state, None).await }
        });

        // Wait briefly for socket creation.
        for _ in 0..50 {
            if socket_path.exists() {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
        assert!(socket_path.exists(), "bridge socket must be created");
        let mode = std::fs::metadata(&socket_path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600, "bridge socket must be user-only 0600");

        let stream = tokio::net::UnixStream::connect(&socket_path).await.unwrap();
        let (r, mut w) = tokio::io::split(stream);
        let mut reader = BufReader::new(r);
        let req = wrap_envelope(
            r#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"list_boards","arguments":{}}}"#,
            Some("a"),
        )
        .unwrap();
        w.write_all(req.as_bytes()).await.unwrap();
        w.write_all(b"\n").await.unwrap();
        w.flush().await.unwrap();

        let mut reply = String::new();
        reader.read_line(&mut reply).await.unwrap();
        let parsed: Value = serde_json::from_str(reply.trim()).unwrap();
        let boards = parsed["result"]["structuredContent"]["boards"]
            .as_array()
            .unwrap();
        assert_eq!(boards.len(), 1);
        assert_eq!(boards[0]["id"], "a");

        listener_task.abort();
        let _ = std::fs::remove_file(&socket_path);
        let _ = std::fs::remove_dir_all(&root);
    }
}
