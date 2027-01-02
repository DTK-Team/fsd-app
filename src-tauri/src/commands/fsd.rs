use std::collections::hash_map::DefaultHasher;
use std::collections::HashMap;
use std::fs;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use fsd_contract::{
    BoardAccessRole, BoardDocument, BoardMeta, BoardSnapshot, ContractError, OpenFsdResult,
    StorageWarning, StorageWarningKind, CURRENT_SCHEMA_VERSION,
};
use fsd_core::core::json_values_equal;
use fsd_core::utils::fsd_archive::{
    collect_referenced_assets, extract_fsd_zip_staged, write_fsd_zip_atomic_with_snapshots,
    ArchiveError, ImportError,
};
use fsd_core::utils::{
    append_wal_frame_sync, load_loro_doc_with_recovery, log_error, log_warn,
    recover_interrupted_asset_swap, save_doc_to_disk, save_doc_to_disk_sync, should_compact_wal,
    wal_path_for, write_bytes_atomic_durable, LoadSource,
};
use loro::{CommitOptions, Container, ExportMode, LoroDoc, LoroMap, LoroValue, UndoManager, ValueOrContainer};
use serde::{Deserialize, Serialize};
use tauri::{Emitter, Manager};
use tokio::sync::RwLock;

const IMAGE_EXTENSIONS: [&str; 4] = ["png", "jpg", "gif", "webp"];
const MAX_IMAGE_BYTES: usize = 10 * 1024 * 1024;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FsdSyncEvent {
    pub board_id: String,
    pub path: String,
    pub ok: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub renamed_from_finder: Option<bool>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub struct FileIdentity {
    pub dev: u64,
    pub ino: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct LinkedFsdEntry {
    pub path: PathBuf,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file_id: Option<FileIdentity>,
}

impl LinkedFsdEntry {
    fn from_path(path: PathBuf) -> Self {
        let file_id = read_file_identity(&path);
        Self { path, file_id }
    }
}

#[cfg(unix)]
fn read_file_identity(path: &Path) -> Option<FileIdentity> {
    use std::os::unix::fs::MetadataExt;
    let meta = fs::metadata(path).ok()?;
    Some(FileIdentity {
        dev: meta.dev(),
        ino: meta.ino(),
    })
}

#[cfg(not(unix))]
fn read_file_identity(_path: &Path) -> Option<FileIdentity> {
    None
}

fn is_same_target_file(
    old_path: &Path,
    new_path: &Path,
    old_id: Option<FileIdentity>,
    target_id: Option<FileIdentity>,
) -> bool {
    match (old_id, target_id) {
        (Some(a), Some(b)) => a == b,
        _ => {
            if old_path.parent() != new_path.parent() {
                return false;
            }
            match (
                old_path.file_name().and_then(|n| n.to_str()),
                new_path.file_name().and_then(|n| n.to_str()),
            ) {
                (Some(old_name), Some(new_name)) => {
                    old_name != new_name && old_name.eq_ignore_ascii_case(new_name)
                }
                _ => false,
            }
        }
    }
}

fn strip_fsd_suffix(raw: &str) -> &str {
    let trimmed = raw.trim();
    if trimmed
        .len()
        .checked_sub(4)
        .is_some_and(|idx| trimmed.as_bytes()[idx..].eq_ignore_ascii_case(b".fsd"))
    {
        trimmed[..trimmed.len() - 4].trim()
    } else {
        trimmed
    }
}

fn title_from_fsd_path(path: &Path) -> Option<String> {
    let base = strip_fsd_suffix(path.file_name()?.to_str()?);
    if base.is_empty() {
        None
    } else {
        Some(base.to_string())
    }
}

fn find_renamed_fsd_in_parent(old_path: &Path, target_id: FileIdentity) -> Option<PathBuf> {
    let parent = old_path.parent()?;
    let entries = fs::read_dir(parent).ok()?;
    for entry in entries.flatten() {
        let candidate = entry.path();
        if candidate == old_path {
            continue;
        }
        let is_fsd = candidate
            .extension()
            .and_then(|ext| ext.to_str())
            .is_some_and(|ext| ext.eq_ignore_ascii_case("fsd"));
        if !is_fsd || !candidate.is_file() {
            continue;
        }
        if read_file_identity(&candidate) == Some(target_id) {
            return Some(candidate);
        }
    }
    None
}

const LINKED_PATHS_FILE: &str = "linked-fsd-paths.json";
const LINKED_SYNC_DEBOUNCE_MS: u64 = 2500;
const LINKED_WATCH_INTERVAL_MS: u64 = 1500;
/// Debounce window for writing fallback `manifest.json`/`document.json` after WAL durability.
const PERSIST_DEBOUNCE_MS: u64 = 2500;

fn load_linked_paths(data_root: &Path) -> HashMap<String, LinkedFsdEntry> {
    let path = data_root.join(LINKED_PATHS_FILE);
    let Ok(raw) = fs::read_to_string(&path) else {
        return HashMap::new();
    };
    let parsed: HashMap<String, serde_json::Value> = match serde_json::from_str(&raw) {
        Ok(map) => map,
        Err(err) => {
            log_error(&format!("[fsd] không đọc được {LINKED_PATHS_FILE}: {err}"));
            return HashMap::new();
        }
    };
    let mut result = HashMap::with_capacity(parsed.len());
    for (board_id, value) in parsed {
        if let Some(path_str) = value.as_str() {
            let trimmed = path_str.trim();
            if !trimmed.is_empty() {
                result.insert(board_id, LinkedFsdEntry::from_path(PathBuf::from(trimmed)));
            }
            continue;
        }
        match serde_json::from_value::<LinkedFsdEntry>(value) {
            Ok(mut entry) => {
                if entry.file_id.is_none() {
                    entry.file_id = read_file_identity(&entry.path);
                }
                result.insert(board_id, entry);
            }
            Err(err) => {
                log_warn(&format!(
                    "[fsd] bỏ qua mục linked path không hợp lệ ({board_id}): {err}"
                ));
            }
        }
    }
    result
}

#[derive(Debug, Clone)]
pub struct FsdBundle {
    pub meta: BoardMeta,
    pub document: BoardDocument,
    pub asset_roots: Vec<PathBuf>,
}

impl FsdBundle {
    pub fn read_asset_bytes(&self, entry: &str) -> Result<Vec<u8>, ArchiveError> {
        for root in &self.asset_roots {
            let candidate = root.join(entry);
            if candidate.is_file() {
                return std::fs::read(&candidate).map_err(ArchiveError::from);
            }
        }
        Err(ArchiveError::Io(format!("Asset not available: {entry}")))
    }

    pub fn read_snapshot_files(&self) -> std::collections::BTreeMap<String, Vec<u8>> {
        let mut files = std::collections::BTreeMap::new();
        let Some(board_dir) = self.asset_roots.first() else {
            return files;
        };
        for snap in &self.document.snapshots {
            if validate_snapshot_id(&snap.id).is_err() {
                continue;
            }
            let path = snapshot_payload_path(board_dir, &snap.id);
            if let Ok(bytes) = std::fs::read(&path) {
                files.insert(format!("snapshots/{}.json", snap.id), bytes);
            }
        }
        files
    }
}

const ORIGIN_LOCAL: &str = "local";
const ORIGIN_REMOTE: &str = "remote";
const ORIGIN_SYSTEM: &str = "system";
const MAX_UNDO_STEPS: usize = 100;
/// Compacts Loro OpLog via shallow snapshot only on board reload once ops exceed this threshold,
/// so an active editing session never unexpectedly loses its in-memory Ctrl/Cmd+Z undo stack.
pub const SHALLOW_SNAPSHOT_OP_THRESHOLD: usize = 500;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UndoRedoState {
    pub can_undo: bool,
    pub can_redo: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UndoRedoResult {
    pub snapshot: BoardSnapshot,
    pub applied: bool,
    pub can_undo: bool,
    pub can_redo: bool,
}

fn create_board_undo_manager(doc: &LoroDoc) -> Arc<std::sync::Mutex<UndoManager>> {
    let mut manager = UndoManager::new(doc);
    manager.set_merge_interval(0);
    manager.set_max_undo_steps(MAX_UNDO_STEPS);
    manager.add_exclude_origin_prefix(ORIGIN_REMOTE);
    manager.add_exclude_origin_prefix(ORIGIN_SYSTEM);
    Arc::new(std::sync::Mutex::new(manager))
}

fn compact_loro_shallow_if_needed(doc: LoroDoc, threshold: usize) -> (LoroDoc, bool) {
    if doc.len_ops() <= threshold {
        return (doc, false);
    }
    let frontiers = doc.oplog_frontiers();
    if frontiers.is_empty() {
        return (doc, false);
    }
    match doc.export(ExportMode::shallow_snapshot(&frontiers)) {
        Ok(bytes) => {
            let compacted = LoroDoc::new();
            match compacted.import(&bytes) {
                Ok(_) => (compacted, true),
                Err(err) => {
                    log_warn(&format!(
                        "[fsd] bỏ qua shallow snapshot compaction vì import lỗi: {err}"
                    ));
                    (doc, false)
                }
            }
        }
        Err(err) => {
            log_warn(&format!(
                "[fsd] bỏ qua shallow snapshot compaction vì export lỗi: {err}"
            ));
            (doc, false)
        }
    }
}

#[derive(Debug, Clone)]
pub struct StoredBoardRecord {
    pub meta: BoardMeta,
    pub document: BoardDocument,
    pub board_dir: PathBuf,
    pub doc: LoroDoc,
    pub undo_manager: Arc<std::sync::Mutex<UndoManager>>,
    pub dirty_offline: bool,
    pub wal_frames: usize,
}

#[derive(Debug, Clone)]
pub struct AppState {
    pub data_root: PathBuf,
    pub boards: Arc<RwLock<HashMap<String, StoredBoardRecord>>>,
    pub persist_versions: Arc<std::sync::Mutex<HashMap<String, u64>>>,
    pub linked_paths: Arc<RwLock<HashMap<String, LinkedFsdEntry>>>,
    pub sync_versions: Arc<std::sync::Mutex<HashMap<String, u64>>>,
    pub warnings: Arc<std::sync::Mutex<Vec<StorageWarning>>>,
    pub board_io_locks: Arc<std::sync::Mutex<HashMap<String, Arc<tokio::sync::Mutex<()>>>>>,
}

fn diff_nodes(
    prev: &[fsd_contract::ShapeNode],
    next: &[fsd_contract::ShapeNode],
) -> Option<fsd_contract::BoardDelta> {
    let prev_map: HashMap<&str, &fsd_contract::ShapeNode> =
        prev.iter().map(|n| (n.id.as_str(), n)).collect();
    let next_ids: std::collections::HashSet<&str> =
        next.iter().map(|n| n.id.as_str()).collect();
    let mut delta = fsd_contract::BoardDelta::default();
    for node in next {
        match prev_map.get(node.id.as_str()) {
            None => delta.added.push(node.clone()),
            Some(old) if *old != node => delta.updated.push(node.clone()),
            Some(_) => {}
        }
    }
    for old in prev {
        if !next_ids.contains(old.id.as_str()) {
            delta.removed_ids.push(old.id.clone());
        }
    }
    if delta.added.is_empty() && delta.updated.is_empty() && delta.removed_ids.is_empty() {
        None
    } else {
        Some(delta)
    }
}

impl AppState {
    pub fn new(data_root: PathBuf) -> Self {
        let linked_paths = load_linked_paths(&data_root);
        Self {
            data_root,
            boards: Arc::new(RwLock::new(HashMap::new())),
            persist_versions: Arc::new(std::sync::Mutex::new(HashMap::new())),
            linked_paths: Arc::new(RwLock::new(linked_paths)),
            sync_versions: Arc::new(std::sync::Mutex::new(HashMap::new())),
            warnings: Arc::new(std::sync::Mutex::new(Vec::new())),
            board_io_locks: Arc::new(std::sync::Mutex::new(HashMap::new())),
        }
    }

    fn board_io_lock(&self, board_id: &str) -> Arc<tokio::sync::Mutex<()>> {
        let mut guard = self
            .board_io_locks
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        guard
            .entry(board_id.to_string())
            .or_insert_with(|| Arc::new(tokio::sync::Mutex::new(())))
            .clone()
    }

    pub fn record_warning(&self, warning: StorageWarning) {
        let mut guard = self.warnings.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(existing) = guard
            .iter_mut()
            .find(|w| w.board_id == warning.board_id && w.kind == warning.kind)
        {
            *existing = warning;
        } else {
            guard.push(warning);
        }
    }

    pub fn get_storage_warnings(&self) -> Vec<StorageWarning> {
        self.warnings
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    pub fn dismiss_storage_warning(&self, board_id: &str, kind: StorageWarningKind) -> bool {
        let mut guard = self.warnings.lock().unwrap_or_else(|e| e.into_inner());
        let before = guard.len();
        guard.retain(|w| !(w.board_id == board_id && w.kind == kind));
        guard.len() < before
    }

    pub async fn mark_board_dirty_offline(&self, board_id: &str, dirty: bool) {
        if validate_board_id(board_id).is_err() {
            return;
        }
        let mut guard = self.boards.write().await;
        if let Some(record) = guard.get_mut(board_id) {
            record.dirty_offline = dirty;
        }
    }

    pub async fn get_local_loro_snapshot(&self, board_id: &str) -> Option<(LoroDoc, bool)> {
        if validate_board_id(board_id).is_err() {
            return None;
        }
        let guard = self.boards.read().await;
        guard
            .get(board_id)
            .map(|r| (r.doc.clone(), r.dirty_offline))
    }

    pub fn flush_all_sync(&self) {
        let snapshot: Vec<(String, PathBuf, BoardMeta, BoardDocument, LoroDoc)> =
            match self.boards.try_read() {
                Ok(guard) => guard
                    .iter()
                    .map(|(id, r)| {
                        (
                            id.clone(),
                            r.board_dir.clone(),
                            r.meta.clone(),
                            r.document.clone(),
                            r.doc.clone(),
                        )
                    })
                    .collect(),
                Err(_) => return,
            };
        for (board_id, board_dir, meta, document, doc) in snapshot {
            if let Err(err) = persist_board_files(&board_dir, &meta, &document) {
                log_error(&format!("[exit] lưu JSON thất bại ({board_id}): {err}"));
            }
            if let Err(err) = sync_loro_from_document(&doc, &document) {
                log_error(&format!("[exit] sync Loro thất bại ({board_id}): {err}"));
                continue;
            }
            let loro_path = board_dir.join("document.loro");
            if let Err(err) = save_doc_to_disk_sync(&doc, &loro_path) {
                log_error(&format!("[exit] compact Loro thất bại ({board_id}): {err}"));
            }
        }
    }

    pub fn local_storage_root(&self) -> PathBuf {
        self.data_root.clone()
    }

    pub fn boards_assets_dir(&self, board_id: &str) -> PathBuf {
        self.data_root.join("boards").join(board_id).join("assets")
    }

    /// Lưu ảnh người dùng chèn vào thư mục assets của board (nơi export `.fsd` đọc ra).
    pub fn add_board_asset(
        &self,
        board_id: &str,
        extension: &str,
        bytes: &[u8],
    ) -> Result<String, String> {
        // Tên theo nội dung: chèn lại cùng một ảnh không tạo thêm tệp.
        let mut hasher = DefaultHasher::new();
        bytes.hash(&mut hasher);
        let stem = format!("{:016x}-{}", hasher.finish(), bytes.len());
        self.add_board_asset_with_stem(board_id, &stem, extension, bytes)
    }

    /// Kiểm tra định dạng và kích thước ảnh trước khi lưu local / nạp vào iroh-blobs.
    pub fn validate_board_asset(
        &self,
        board_id: &str,
        extension: &str,
        bytes: &[u8],
    ) -> Result<(), String> {
        validate_board_id(board_id)?;
        if !IMAGE_EXTENSIONS.contains(&extension) {
            return Err(format!("Định dạng ảnh không hỗ trợ: {extension}"));
        }
        if bytes.is_empty() || bytes.len() > MAX_IMAGE_BYTES {
            return Err("Ảnh rỗng hoặc lớn hơn 10 MB".to_string());
        }
        Ok(())
    }

    /// Lưu ảnh vào thư mục assets của board với tên gốc cho trước (ví dụ mã BLAKE3 từ iroh-blobs).
    pub fn add_board_asset_with_stem(
        &self,
        board_id: &str,
        stem: &str,
        extension: &str,
        bytes: &[u8],
    ) -> Result<String, String> {
        self.validate_board_asset(board_id, extension, bytes)?;
        if stem.is_empty() || stem.contains(['/', '\\', '\0']) || stem.contains("..") {
            return Err(format!("Tên tệp ảnh không hợp lệ: {stem}"));
        }
        let name = format!("{stem}.{extension}");
        let dir = self.boards_assets_dir(board_id);
        fs::create_dir_all(&dir).map_err(|err| err.to_string())?;
        write_bytes_atomic_durable(&dir.join(&name), bytes, false)
            .map_err(|err| err.to_string())?;
        Ok(format!("assets/{name}"))
    }

    /// Kiểm tra `board_id` và chuẩn đường dẫn `assets/<tên>` (chặn path traversal).
    pub fn validate_board_asset_ref(&self, board_id: &str, asset_ref: &str) -> Result<String, String> {
        validate_board_id(board_id)?;
        let name = asset_ref
            .strip_prefix("assets/")
            .filter(|name| !name.is_empty() && !name.contains(['/', '\\', '\0']) && !name.contains(".."))
            .ok_or_else(|| format!("Đường dẫn ảnh không hợp lệ: {asset_ref}"))?;
        Ok(name.to_string())
    }

    /// Lưu cache ảnh vừa tải từ P2P vào thư mục assets local của board (phục vụ export `.fsd` & mở offline).
    pub fn cache_board_asset(
        &self,
        board_id: &str,
        asset_ref: &str,
        bytes: &[u8],
    ) -> Result<(), String> {
        if bytes.is_empty() || bytes.len() > MAX_IMAGE_BYTES {
            return Err("Ảnh rỗng hoặc lớn hơn 10 MB".to_string());
        }
        let name = self.validate_board_asset_ref(board_id, asset_ref)?;
        let dir = self.boards_assets_dir(board_id);
        fs::create_dir_all(&dir).map_err(|err| err.to_string())?;
        write_bytes_atomic_durable(&dir.join(name), bytes, false).map_err(|err| err.to_string())
    }

    pub fn read_board_asset(&self, board_id: &str, asset_ref: &str) -> Result<Vec<u8>, String> {
        let name = self.validate_board_asset_ref(board_id, asset_ref)?;
        fs::read(self.boards_assets_dir(board_id).join(name)).map_err(|err| err.to_string())
    }

    /// Ghi ngược các `asset_ref` đã chuẩn hoá sang BLAKE3 vào `AppState` và Loro WAL
    /// (dùng `ORIGIN_REMOTE` để không tạo bước Undo cục bộ).
    pub async fn rewrite_node_asset_refs(
        &self,
        board_id: &str,
        rewrites: &[(String, String)],
    ) -> Result<Option<fsd_contract::BoardDelta>, String> {
        if rewrites.is_empty() {
            return Ok(None);
        }
        validate_board_id(board_id)?;
        let rewrite_map: HashMap<&str, &str> = rewrites
            .iter()
            .map(|(id, asset_ref)| (id.as_str(), asset_ref.as_str()))
            .collect();

        let mut guard = self.boards.write().await;
        let record = self.ensure_board_record_mut(&mut guard, board_id)?;
        let mut delta = fsd_contract::BoardDelta::default();
        for node in &mut record.document.nodes {
            if let Some(&canonical_ref) = rewrite_map.get(node.id.as_str()) {
                if node.asset_ref.as_deref() != Some(canonical_ref) {
                    node.asset_ref = Some(canonical_ref.to_string());
                    delta.updated.push(node.clone());
                }
            }
        }
        if delta.updated.is_empty() {
            return Ok(None);
        }

        let before_vv = record.doc.oplog_vv();
        sync_loro_delta_with_origin(&record.doc, &delta, &record.document.nodes, ORIGIN_REMOTE)?;
        persist_wal_delta_since(record, &before_vv)?;
        record.meta.updated_at = now_iso_utc();
        Ok(Some(delta))
    }

    fn persist_linked_paths(&self, map: &HashMap<String, LinkedFsdEntry>) -> Result<(), String> {
        let json = serde_json::to_string_pretty(map).map_err(|err| err.to_string())?;
        write_file_atomic(&self.data_root.join(LINKED_PATHS_FILE), &json)
    }

    pub async fn get_linked_fsd_path(&self, board_id: &str) -> Result<Option<PathBuf>, String> {
        validate_board_id(board_id)?;
        let guard = self.linked_paths.read().await;
        Ok(guard.get(board_id).map(|entry| entry.path.clone()))
    }

    pub async fn set_linked_fsd_path(
        &self,
        board_id: &str,
        dest_path: PathBuf,
    ) -> Result<(), String> {
        validate_board_id(board_id)?;
        let mut guard = self.linked_paths.write().await;
        guard.insert(board_id.to_string(), LinkedFsdEntry::from_path(dest_path));
        self.persist_linked_paths(&guard)
    }

    pub async fn refresh_linked_file_identity(&self, board_id: &str, written_path: &Path) {
        let next_id = read_file_identity(written_path);
        let mut guard = self.linked_paths.write().await;
        let Some(entry) = guard.get_mut(board_id) else {
            return;
        };
        if entry.path != written_path || entry.file_id == next_id {
            return;
        }
        entry.file_id = next_id;
        if let Err(err) = self.persist_linked_paths(&guard) {
            log_error(&format!("[fsd] không cập nhật file_id trong {LINKED_PATHS_FILE}: {err}"));
        }
    }

    /// Nếu tệp `.fsd` đã bị đổi tên trong Finder (cùng thư mục, giữ nguyên dev/ino),
    /// cập nhật liên kết + tiêu đề board và trả về `(new_path, new_title)`.
    pub async fn reconcile_linked_fsd_path(
        &self,
        board_id: &str,
    ) -> Option<(PathBuf, Option<String>)> {
        let entry = self.linked_paths.read().await.get(board_id)?.clone();
        if entry.path.exists() {
            if entry.file_id.is_none() {
                self.refresh_linked_file_identity(board_id, &entry.path).await;
            }
            return None;
        }
        let target_id = entry.file_id?;
        let old_path = entry.path.clone();
        let renamed_path = tokio::task::spawn_blocking(move || {
            find_renamed_fsd_in_parent(&old_path, target_id)
        })
        .await
        .ok()??;

        let new_title = title_from_fsd_path(&renamed_path);
        {
            let mut guard = self.linked_paths.write().await;
            let current = guard.get_mut(board_id)?;
            // Bỏ qua nếu board đã được Save As sang đường dẫn khác trong lúc quét.
            if current.path != entry.path {
                return None;
            }
            current.path = renamed_path.clone();
            current.file_id = Some(target_id);
            if let Err(err) = self.persist_linked_paths(&guard) {
                log_error(&format!(
                    "[fsd] không lưu được đường dẫn mới sau khi đổi tên trong Finder ({board_id}): {err}"
                ));
            }
        }

        if let Some(ref title) = new_title {
            if let Err(err) = self.rename_board_if_changed_async(board_id, title).await {
                log_error(&format!(
                    "[fsd] không cập nhật được tiêu đề sau khi đổi tên trong Finder ({board_id}): {err}"
                ));
            }
        }
        Some((renamed_path, new_title))
    }

    pub fn spawn_linked_fsd_watcher(&self, app: tauri::AppHandle) {
        let state = self.clone();
        tauri::async_runtime::spawn(async move {
            const MAX_MISSING_SCANS: u8 = 5;
            let mut missing_counts: HashMap<(String, PathBuf), u8> = HashMap::new();
            loop {
                let entries: Vec<(String, PathBuf)> = {
                    let guard = state.linked_paths.read().await;
                    guard
                        .iter()
                        .map(|(board_id, entry)| (board_id.clone(), entry.path.clone()))
                        .collect()
                };
                let active_keys: std::collections::HashSet<(String, PathBuf)> =
                    entries.iter().cloned().collect();
                missing_counts.retain(|key, _| active_keys.contains(key));

                let mut updates = Vec::new();
                for (board_id, path) in entries {
                    let key = (board_id.clone(), path.clone());
                    if path.exists() {
                        missing_counts.remove(&key);
                        // Bảo đảm file_id được làm mới nếu trước đó còn None.
                        let _ = state.reconcile_linked_fsd_path(&board_id).await;
                        continue;
                    }
                    let count = missing_counts.entry(key.clone()).or_insert(0);
                    if *count >= MAX_MISSING_SCANS {
                        continue;
                    }
                    if let Some((new_path, new_title)) =
                        state.reconcile_linked_fsd_path(&board_id).await
                    {
                        missing_counts.remove(&key);
                        updates.push((board_id, new_path, new_title));
                    } else {
                        *count = count.saturating_add(1);
                    }
                }
                for (board_id, new_path, new_title) in updates {
                    let event = FsdSyncEvent {
                        board_id: board_id.clone(),
                        path: new_path.to_string_lossy().into_owned(),
                        ok: true,
                        error: None,
                        title: new_title.clone(),
                        renamed_from_finder: Some(true),
                    };
                    let _ = app.emit(&format!("fsd://board/{board_id}/fsd-sync"), event);
                    if let Some(title) = new_title {
                        if let Some(room_state) = app.try_state::<crate::commands::p2p::P2pRoomState>() {
                            let room_state = room_state.inner().clone();
                            tauri::async_runtime::spawn(async move {
                                crate::commands::p2p::broadcast_board_title(room_state, board_id, title).await;
                            });
                        }
                    }
                }
                tokio::time::sleep(std::time::Duration::from_millis(LINKED_WATCH_INTERVAL_MS)).await;
            }
        });
    }

    pub async fn rename_board_and_linked_file(
        &self,
        board_id: &str,
        title: &str,
    ) -> Result<(BoardMeta, Option<PathBuf>), String> {
        validate_board_id(board_id)?;
        let base_title = normalize_board_title(title)?;

        // Đồng bộ trước nếu người dùng vừa đổi tên file trong Finder.
        let _ = self.reconcile_linked_fsd_path(board_id).await;

        {
            let guard = self.boards.read().await;
            ensure_unique_board_title(&guard, board_id, &base_title)?;
        }

        let prev_entry = self.linked_paths.read().await.get(board_id).cloned();
        let renamed_file: Option<(PathBuf, PathBuf, Option<FileIdentity>)> =
            if let Some(ref entry) = prev_entry {
                if entry.path.is_file() {
                    let parent = entry.path.parent().map(Path::to_path_buf);
                    if let Some(parent_dir) = parent {
                        let new_path = parent_dir.join(sanitize_default_fsd_filename(&base_title));
                        if new_path != entry.path {
                            let old_id = read_file_identity(&entry.path);
                            if new_path.exists() {
                                let target_id = read_file_identity(&new_path);
                                if !is_same_target_file(&entry.path, &new_path, old_id, target_id) {
                                    return Err(format!(
                                        "Tệp \"{}\" đã tồn tại trong cùng thư mục.",
                                        sanitize_default_fsd_filename(&base_title)
                                    ));
                                }
                            }
                            let old_path = entry.path.clone();
                            let new_path_clone = new_path.clone();
                            tokio::task::spawn_blocking(move || fs::rename(&old_path, &new_path_clone))
                                .await
                                .map_err(|err| err.to_string())?
                                .map_err(|err| format!("Không thể đổi tên tệp .fsd: {err}"))?;
                            let updated_id = read_file_identity(&new_path);
                            {
                                let mut guard = self.linked_paths.write().await;
                                guard.insert(
                                    board_id.to_string(),
                                    LinkedFsdEntry {
                                        path: new_path.clone(),
                                        file_id: updated_id,
                                    },
                                );
                                self.persist_linked_paths(&guard)?;
                            }
                            Some((entry.path.clone(), new_path, entry.file_id))
                        } else {
                            None
                        }
                    } else {
                        None
                    }
                } else {
                    None
                }
            } else {
                None
            };

        let meta_res = match self.rename_board_if_changed_async(board_id, &base_title).await {
            Ok(Some(meta)) => Ok(meta),
            Ok(None) => self
                .open_board_async(board_id)
                .await
                .map(|snap| snap.meta),
            Err(err) => Err(err),
        };

        let meta = match meta_res {
            Ok(meta) => meta,
            Err(err) => {
                // Hoàn tác tên tệp nếu cập nhật metadata board thất bại.
                if let Some((old_path, new_path, old_id)) = renamed_file {
                    let _ = fs::rename(&new_path, &old_path);
                    let mut guard = self.linked_paths.write().await;
                    guard.insert(
                        board_id.to_string(),
                        LinkedFsdEntry {
                            path: old_path,
                            file_id: old_id,
                        },
                    );
                    let _ = self.persist_linked_paths(&guard);
                }
                return Err(err);
            }
        };

        let active_path = renamed_file
            .map(|(_, new_path, _)| new_path)
            .or_else(|| prev_entry.map(|e| e.path));
        Ok((meta, active_path))
    }

    pub fn remove_linked_fsd_path_sync(&self, board_id: &str) {
        let _ = self.next_sync_generation(board_id);
        match self.linked_paths.try_write() {
            Ok(mut guard) => {
                if guard.remove(board_id).is_some() {
                    if let Err(err) = self.persist_linked_paths(&guard) {
                        log_error(&format!("[fsd] không cập nhật được {LINKED_PATHS_FILE}: {err}"));
                    }
                }
            }
            Err(_) => {
                log_warn(&format!(
                    "[fsd] bỏ qua xóa liên kết .fsd cho {board_id}: linked_paths đang bận"
                ));
            }
        }
    }

    pub fn next_sync_generation(&self, board_id: &str) -> u64 {
        let mut versions = self.sync_versions.lock().unwrap_or_else(|e| e.into_inner());
        let entry = versions.entry(board_id.to_string()).or_insert(0);
        *entry += 1;
        *entry
    }

    pub fn schedule_sync_linked_fsd(&self, board_id: String, app: Option<tauri::AppHandle>) {
        // Fast path: bỏ qua ngay nếu board chưa liên kết file .fsd nào.
        if let Ok(guard) = self.linked_paths.try_read() {
            if !guard.contains_key(&board_id) {
                return;
            }
        }

        let version = self.next_sync_generation(&board_id);
        let state = self.clone();
        tauri::async_runtime::spawn(async move {
            tokio::time::sleep(std::time::Duration::from_millis(LINKED_SYNC_DEBOUNCE_MS)).await;
            let is_latest = {
                let guard = state
                    .sync_versions
                    .lock()
                    .unwrap_or_else(|e| e.into_inner());
                guard.get(&board_id).copied() == Some(version)
            };
            if !is_latest {
                return;
            }
            let renamed_info = state.reconcile_linked_fsd_path(&board_id).await;
            let Some(dest_path) = state
                .linked_paths
                .read()
                .await
                .get(&board_id)
                .map(|entry| entry.path.clone())
            else {
                return;
            };
            let path_display = dest_path.to_string_lossy().into_owned();
            let result = write_board_fsd_archive(&state, &board_id, dest_path).await;
            let is_still_latest = {
                let guard = state
                    .sync_versions
                    .lock()
                    .unwrap_or_else(|e| e.into_inner());
                guard.get(&board_id).copied() == Some(version)
            };
            let event = match result {
                Ok(written_path) => {
                    state
                        .refresh_linked_file_identity(&board_id, &written_path)
                        .await;
                    FsdSyncEvent {
                        board_id: board_id.clone(),
                        path: path_display,
                        ok: true,
                        error: None,
                        title: renamed_info.as_ref().and_then(|(_, t)| t.clone()),
                        renamed_from_finder: renamed_info.as_ref().map(|_| true),
                    }
                }
                Err(err) => {
                    let message = export_error_message(&err);
                    log_error(&format!(
                        "[fsd] đồng bộ tự động .fsd thất bại ({board_id}): {message}"
                    ));
                    if !is_still_latest {
                        return;
                    }
                    FsdSyncEvent {
                        board_id: board_id.clone(),
                        path: path_display,
                        ok: false,
                        error: Some(message),
                        title: None,
                        renamed_from_finder: None,
                    }
                }
            };
            if let Some(handle) = app {
                let _ = handle.emit(&format!("fsd://board/{board_id}/fsd-sync"), event);
            }
        });
    }

    fn bump_persist_version(&self, board_id: &str) -> u64 {
        let mut versions = self
            .persist_versions
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let entry = versions.entry(board_id.to_string()).or_insert(0);
        *entry += 1;
        *entry
    }

    pub fn schedule_persist(
        &self,
        board_id: String,
        board_dir: PathBuf,
        meta: BoardMeta,
        document: BoardDocument,
        doc: LoroDoc,
    ) {
        let version = self.bump_persist_version(&board_id);
        let versions = self.persist_versions.clone();
        let boards = self.boards.clone();
        let io_lock = self.board_io_lock(&board_id);
        let loro_path = board_dir.join("document.loro");
        tauri::async_runtime::spawn(async move {
            tokio::time::sleep(std::time::Duration::from_millis(300)).await;
            let _io_guard = io_lock.lock().await;
            let is_latest = {
                let guard = versions.lock().unwrap_or_else(|e| e.into_inner());
                guard.get(&board_id).copied() == Some(version)
            };
            if !is_latest || !boards.read().await.contains_key(&board_id) {
                return;
            }
            let board_id_for_json = board_id.clone();
            let json_res = tokio::task::spawn_blocking(move || {
                persist_board_files(&board_dir, &meta, &document)
            })
            .await;
            match json_res {
                Ok(Err(err)) => {
                    log_error(&format!(
                        "[fsd] lưu JSON thất bại ({board_id_for_json}): {err}"
                    ));
                    return;
                }
                Err(err) => {
                    log_error(&format!(
                        "[fsd] task lưu board lỗi ({board_id_for_json}): {err}"
                    ));
                    return;
                }
                Ok(Ok(())) => {}
            }
            if let Err(err) = save_doc_to_disk(&doc, &loro_path).await {
                log_error(&format!("[fsd] lưu Loro thất bại ({board_id}): {err}"));
            }
        });
    }

    /// Debounced fallback JSON persistence (`manifest.json` + `document.json`) for command edits.
    /// Avoids cloning `BoardDocument` on the command hot path and leaves `document.loro` compaction
    /// to WAL thresholds (`should_compact_wal`) and app exit (`flush_all_sync`).
    pub fn schedule_persist_json_only(&self, board_id: String) {
        let version = self.bump_persist_version(&board_id);
        let state = self.clone();
        let io_lock = self.board_io_lock(&board_id);
        tauri::async_runtime::spawn(async move {
            tokio::time::sleep(std::time::Duration::from_millis(PERSIST_DEBOUNCE_MS)).await;
            let _io_guard = io_lock.lock().await;
            let is_latest = {
                let guard = state
                    .persist_versions
                    .lock()
                    .unwrap_or_else(|e| e.into_inner());
                guard.get(&board_id).copied() == Some(version)
            };
            if !is_latest {
                return;
            }
            let snapshot_for_json = {
                let guard = state.boards.read().await;
                guard
                    .get(&board_id)
                    .map(|r| (r.board_dir.clone(), r.meta.clone(), r.document.clone()))
            };
            let Some((board_dir, meta, document)) = snapshot_for_json else {
                return;
            };
            let board_id_for_log = board_id.clone();
            let json_res = tokio::task::spawn_blocking(move || {
                persist_board_files(&board_dir, &meta, &document)
            })
            .await;
            match json_res {
                Ok(Err(err)) => {
                    log_error(&format!(
                        "[fsd] lưu JSON thất bại ({board_id_for_log}): {err}"
                    ));
                }
                Err(err) => {
                    log_error(&format!(
                        "[fsd] task lưu board lỗi ({board_id_for_log}): {err}"
                    ));
                }
                Ok(Ok(())) => {}
            }
        });
    }

    pub async fn upsert_board(
        &self,
        meta: BoardMeta,
        document: BoardDocument,
    ) -> Result<PathBuf, String> {
        validate_board_id(&meta.id)?;
        let board_dir = self.data_root.join("boards").join(&meta.id);
        persist_board_files(&board_dir, &meta, &document)?;
        let doc = LoroDoc::new();
        sync_loro_from_document_with_origin(&doc, &document, ORIGIN_SYSTEM)?;
        let loro_path = board_dir.join("document.loro");
        save_doc_to_disk_sync(&doc, &loro_path).map_err(|e| e.to_string())?;
        let undo_manager = create_board_undo_manager(&doc);
        let mut guard = self.boards.write().await;
        guard.insert(
            meta.id.clone(),
            StoredBoardRecord {
                meta,
                document,
                board_dir: board_dir.clone(),
                doc,
                undo_manager,
                dirty_offline: false,
                wal_frames: 0,
            },
        );
        Ok(board_dir)
    }

    pub async fn apply_remote_document(
        &self,
        board_id: &str,
        mut document: BoardDocument,
    ) -> Result<Option<fsd_contract::BoardDelta>, String> {
        validate_board_id(board_id)?;
        let (delta, board_dir, meta, doc, next_doc) = {
            let mut guard = self.boards.write().await;
            let record = self.ensure_board_record_mut(&mut guard, board_id)?;
            // Bảo vệ spec 5A: nếu board đang có chỉnh sửa offline chưa merge lên FSDCore,
            // cấm ghi đè mù `record.document = document.clone()`.
            if record.dirty_offline {
                log_warn(&format!(
                    "[fsd] bỏ qua apply_remote_document ({board_id}) vì đang có chỉnh sửa offline chưa đồng bộ"
                ));
                return Ok(None);
            }
            if document.tabs.is_none() {
                document.tabs = record.document.tabs.clone();
            }
            if document.active_tab_id.is_none() {
                document.active_tab_id = record.document.active_tab_id.clone();
            }
            // Snapshots are reconciled separately via `apply_remote_snapshots_async` with full payloads.
            document.snapshots = record.document.snapshots.clone();
            let Some(delta) = diff_nodes(&record.document.nodes, &document.nodes) else {
                return Ok(None);
            };
            record.document = document.clone();
            record.meta.updated_at = now_iso_utc();
            let _ = sync_loro_from_document_with_origin(&record.doc, &record.document, ORIGIN_REMOTE);
            (
                delta,
                record.board_dir.clone(),
                record.meta.clone(),
                record.doc.clone(),
                document,
            )
        };
        self.schedule_persist(board_id.to_string(), board_dir, meta, next_doc, doc);
        self.schedule_sync_linked_fsd(board_id.to_string(), None);
        Ok(Some(delta))
    }

    pub fn list_boards_sync(&self) -> Result<Vec<BoardMeta>, String> {
        let mut metas: Vec<BoardMeta> = if let Ok(guard) = self.boards.try_read() {
            guard.values().map(|record| record.meta.clone()).collect()
        } else {
            Vec::new()
        };

        let boards_dir = self.data_root.join("boards");
        if let Ok(entries) = std::fs::read_dir(&boards_dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if !path.is_dir() {
                    continue;
                }
                let folder_name = path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("")
                    .to_string();
                let manifest_path = path.join("manifest.json");
                if manifest_path.is_file() {
                    match std::fs::read_to_string(&manifest_path) {
                        Ok(raw) => match serde_json::from_str::<BoardMeta>(&raw) {
                            Ok(mut meta) => {
                                resolve_legacy_meta_timestamps(&path, &mut meta);
                                if !metas.iter().any(|existing| existing.id == meta.id) {
                                    metas.push(meta);
                                }
                            }
                            Err(err) => {
                                log_warn(&format!(
                                    "[fsd] manifest.json lỗi ({folder_name}): {err}"
                                ));
                                self.record_warning(StorageWarning {
                                    board_id: folder_name,
                                    kind: StorageWarningKind::ManifestCorrupt,
                                    message: "Tệp thông tin bảng bị lỗi định dạng, đã tạm bỏ qua để giữ an toàn dữ liệu.".to_string(),
                                    detail: Some(err.to_string()),
                                });
                            }
                        },
                        Err(err) => {
                            log_warn(&format!(
                                "[fsd] không đọc được manifest.json ({folder_name}): {err}"
                            ));
                            self.record_warning(StorageWarning {
                                board_id: folder_name,
                                kind: StorageWarningKind::ManifestCorrupt,
                                message: "Không đọc được tệp thông tin bảng, đã tạm bỏ qua.".to_string(),
                                detail: Some(err.to_string()),
                            });
                        }
                    }
                    continue;
                }
                let loro_path = path.join("document.loro");
                if loro_path.is_file() || fsd_core::utils::backup_path_for(&loro_path).is_file() {
                    if let Some(board_id) = path.file_name().and_then(|n| n.to_str()) {
                        if validate_board_id(board_id).is_ok()
                            && !metas.iter().any(|existing| existing.id == board_id)
                        {
                            if let Ok(Some((_doc, document, warnings))) =
                                try_load_document_from_loro_with_recovery(&loro_path, board_id)
                            {
                                for warning in warnings {
                                    self.record_warning(warning);
                                }
                                let mut meta =
                                    build_default_board_record(&self.data_root, board_id).meta;
                                if let Some(mtime) = latest_board_mtime_iso(&path) {
                                    meta.created_at = mtime.clone();
                                    meta.updated_at = mtime;
                                }
                                let _ = persist_board_files(&path, &meta, &document);
                                metas.push(meta);
                            }
                        }
                    }
                }
            }
        }

        metas.sort_by(|a, b| a.id.cmp(&b.id));
        Ok(metas)
    }

    pub async fn open_board_async(&self, board_id: &str) -> Result<BoardSnapshot, String> {
        validate_board_id(board_id)?;
        {
            let guard = self.boards.read().await;
            if let Some(record) = guard.get(board_id) {
                return Ok(BoardSnapshot {
                    meta: record.meta.clone(),
                    nodes: record.document.nodes.clone(),
                    snapshots: record.document.snapshots.clone(),
                    tabs: record.document.tabs.clone(),
                    active_tab_id: record.document.active_tab_id.clone(),
                });
            }
        }
        let mut guard = self.boards.write().await;
        let record = self.ensure_board_record_mut(&mut guard, board_id)?;
        Ok(BoardSnapshot {
            meta: record.meta.clone(),
            nodes: record.document.nodes.clone(),
            snapshots: record.document.snapshots.clone(),
            tabs: record.document.tabs.clone(),
            active_tab_id: record.document.active_tab_id.clone(),
        })
    }

    pub fn open_board_sync(&self, board_id: &str) -> Result<BoardSnapshot, String> {
        validate_board_id(board_id)?;

        if let Ok(guard) = self.boards.try_read() {
            if let Some(record) = guard.get(board_id) {
                return Ok(BoardSnapshot {
                    meta: record.meta.clone(),
                    nodes: record.document.nodes.clone(),
                    snapshots: record.document.snapshots.clone(),
                    tabs: record.document.tabs.clone(),
                    active_tab_id: record.document.active_tab_id.clone(),
                });
            }
        }

        let mut guard = self
            .boards
            .try_write()
            .map_err(|_| "Board state đang bận".to_string())?;
        let record = self.ensure_board_record_mut(&mut guard, board_id)?;

        Ok(BoardSnapshot {
            meta: record.meta.clone(),
            nodes: record.document.nodes.clone(),
            snapshots: record.document.snapshots.clone(),
            tabs: record.document.tabs.clone(),
            active_tab_id: record.document.active_tab_id.clone(),
        })
    }

    fn ensure_board_record_mut<'a>(
        &self,
        guard: &'a mut HashMap<String, StoredBoardRecord>,
        board_id: &str,
    ) -> Result<&'a mut StoredBoardRecord, String> {
        if !guard.contains_key(board_id) {
            let record = match load_board_record_from_disk(&self.data_root, board_id) {
                Ok((Some(loaded), warnings)) => {
                    for warning in warnings {
                        self.record_warning(warning);
                    }
                    loaded
                }
                Ok((None, warnings)) => {
                    for warning in warnings {
                        self.record_warning(warning);
                    }
                    let created = build_default_board_record(&self.data_root, board_id);
                    persist_board_files(&created.board_dir, &created.meta, &created.document)?;
                    created
                }
                Err((err, warnings)) => {
                    for warning in warnings {
                        self.record_warning(warning);
                    }
                    return Err(err);
                }
            };
            guard.insert(board_id.to_string(), record);
        }
        guard
            .get_mut(board_id)
            .ok_or_else(|| format!("Board not found: {board_id}"))
    }

    pub async fn rename_board_if_changed_async(
        &self,
        board_id: &str,
        title: &str,
    ) -> Result<Option<BoardMeta>, String> {
        validate_board_id(board_id)?;
        let Ok(base_title) = normalize_board_title(title) else {
            return Ok(None);
        };
        let (board_dir, meta) = {
            let mut guard = self.boards.write().await;
            let record = self.ensure_board_record_mut(&mut guard, board_id)?;
            if record.meta.title == base_title {
                return Ok(None);
            }
            record.meta.title = base_title;
            record.meta.updated_at = now_iso_utc();
            (record.board_dir.clone(), record.meta.clone())
        };
        let meta_ret = meta.clone();
        tokio::task::spawn_blocking(move || persist_manifest(&board_dir, &meta))
            .await
            .map_err(|e| e.to_string())??;
        Ok(Some(meta_ret))
    }

    pub fn rename_board_sync(&self, board_id: &str, title: &str) -> Result<BoardMeta, String> {
        validate_board_id(board_id)?;
        let base_title = normalize_board_title(title)?;

        let mut guard = self
            .boards
            .try_write()
            .map_err(|_| "Board state đang bận".to_string())?;
        ensure_unique_board_title(&guard, board_id, &base_title)?;
        let record = self.ensure_board_record_mut(&mut guard, board_id)?;
        if record.meta.title == base_title {
            return Ok(record.meta.clone());
        }
        record.meta.title = base_title;
        record.meta.updated_at = now_iso_utc();
        persist_manifest(&record.board_dir, &record.meta)?;

        Ok(record.meta.clone())
    }

    pub fn delete_board_sync(&self, board_id: &str) -> Result<(), String> {
        validate_board_id(board_id)?;
        self.bump_persist_version(board_id);

        let mut guard = self
            .boards
            .try_write()
            .map_err(|_| "Board state đang bận".to_string())?;
        let board_dir = guard
            .remove(board_id)
            .map(|r| r.board_dir)
            .unwrap_or_else(|| self.data_root.join("boards").join(board_id));
        drop(guard);

        if board_dir.is_dir() {
            fs::remove_dir_all(&board_dir).map_err(|e| e.to_string())?;
        }
        self.remove_linked_fsd_path_sync(board_id);
        Ok(())
    }

    pub async fn delete_board_async(&self, board_id: &str) -> Result<(), String> {
        validate_board_id(board_id)?;
        let io_lock = self.board_io_lock(board_id);
        let _io_guard = io_lock.lock().await;
        self.bump_persist_version(board_id);

        let board_dir = {
            let mut guard = self.boards.write().await;
            guard
                .remove(board_id)
                .map(|r| r.board_dir)
                .unwrap_or_else(|| self.data_root.join("boards").join(board_id))
        };

        if board_dir.is_dir() {
            let dir = board_dir.clone();
            tokio::task::spawn_blocking(move || fs::remove_dir_all(&dir))
                .await
                .map_err(|e| e.to_string())?
                .map_err(|e| e.to_string())?;
        }
        self.remove_linked_fsd_path_sync(board_id);
        Ok(())
    }

    pub async fn board_exists(&self, board_id: &str) -> bool {
        if validate_board_id(board_id).is_err() {
            return false;
        }
        if self.boards.read().await.contains_key(board_id) {
            return true;
        }
        self.data_root.join("boards").join(board_id).is_dir()
    }

    pub fn dispatch_command_sync(
        &self,
        board_id: &str,
        command: fsd_contract::BoardCommand,
    ) -> Result<BoardSnapshot, String> {
        let (snapshot, _) = self.dispatch_command_with_delta(board_id, command)?;
        Ok(snapshot)
    }

    /// Fast path for interactive editor commands: applies command delta to memory and Loro in
    /// O(|delta| * F), releases the global `boards` write lock BEFORE running WAL disk I/O in
    /// `spawn_blocking`, and never clones the full `BoardSnapshot` or `BoardDocument`.
    pub async fn dispatch_command_delta_only_async(
        &self,
        board_id: &str,
        command: fsd_contract::BoardCommand,
    ) -> Result<(fsd_contract::BoardDelta, bool), String> {
        validate_board_id(board_id)?;
        let io_lock = self.board_io_lock(board_id);
        let _io_guard = io_lock.lock().await;

        let (delta, has_changes, pending_wal) = {
            let mut guard = self.boards.write().await;
            let record = self.ensure_board_record_mut(&mut guard, board_id)?;
            let delta = apply_command_delta_to_record(record, command);
            let has_changes = !delta.added.is_empty()
                || !delta.updated.is_empty()
                || !delta.removed_ids.is_empty();
            let pending_wal = if has_changes {
                record.meta.updated_at = now_iso_utc();
                record.dirty_offline = true;
                prepare_wal_write_for_delta(record, &delta)?
            } else {
                None
            };
            (delta, has_changes, pending_wal)
        };

        if let Some(pending) = pending_wal {
            let compacted = tokio::task::spawn_blocking(move || flush_pending_wal_sync(pending))
                .await
                .map_err(|err| err.to_string())??;
            if compacted {
                let mut guard = self.boards.write().await;
                if let Some(record) = guard.get_mut(board_id) {
                    record.wal_frames = 0;
                }
            }
        }

        Ok((delta, has_changes))
    }

    pub async fn dispatch_command_with_delta_async(
        &self,
        board_id: &str,
        command: fsd_contract::BoardCommand,
    ) -> Result<
        (
            BoardSnapshot,
            fsd_contract::BoardDelta,
            Option<(PathBuf, BoardMeta, BoardDocument, LoroDoc)>,
        ),
        String,
    > {
        validate_board_id(board_id)?;
        let io_lock = self.board_io_lock(board_id);
        let _io_guard = io_lock.lock().await;

        let (snapshot, delta, persist_args, pending_wal) = {
            let mut guard = self.boards.write().await;
            let record = self.ensure_board_record_mut(&mut guard, board_id)?;
            let (mut snapshot, delta) = apply_command_to_record(record, command);
            let has_changes = !delta.added.is_empty()
                || !delta.updated.is_empty()
                || !delta.removed_ids.is_empty();
            let pending_wal = if has_changes {
                record.meta.updated_at = now_iso_utc();
                snapshot.meta.updated_at = record.meta.updated_at.clone();
                record.dirty_offline = true;
                prepare_wal_write_for_delta(record, &delta)?
            } else {
                None
            };
            let persist_args = has_changes.then(|| {
                (
                    record.board_dir.clone(),
                    record.meta.clone(),
                    record.document.clone(),
                    record.doc.clone(),
                )
            });
            (snapshot, delta, persist_args, pending_wal)
        };

        if let Some(pending) = pending_wal {
            let compacted = tokio::task::spawn_blocking(move || flush_pending_wal_sync(pending))
                .await
                .map_err(|err| err.to_string())??;
            if compacted {
                let mut guard = self.boards.write().await;
                if let Some(record) = guard.get_mut(board_id) {
                    record.wal_frames = 0;
                }
            }
        }

        Ok((snapshot, delta, persist_args))
    }

    pub fn dispatch_command_with_delta(
        &self,
        board_id: &str,
        command: fsd_contract::BoardCommand,
    ) -> Result<(BoardSnapshot, fsd_contract::BoardDelta), String> {
        validate_board_id(board_id)?;

        let mut guard = self
            .boards
            .try_write()
            .map_err(|_| "Board state đang bận".to_string())?;

        let record = self.ensure_board_record_mut(&mut guard, board_id)?;
        let (mut snapshot, delta) = apply_command_to_record(record, command);

        let has_changes =
            !delta.added.is_empty() || !delta.updated.is_empty() || !delta.removed_ids.is_empty();
        if has_changes {
            record.meta.updated_at = now_iso_utc();
            snapshot.meta.updated_at = record.meta.updated_at.clone();
            record.dirty_offline = true;
            commit_record_delta_wal_sync(record, &delta)?;
        }

        Ok((snapshot, delta))
    }

    pub async fn get_undo_redo_state_async(&self, board_id: &str) -> Result<UndoRedoState, String> {
        validate_board_id(board_id)?;
        let guard = self.boards.read().await;
        let Some(record) = guard.get(board_id) else {
            return Ok(UndoRedoState {
                can_undo: false,
                can_redo: false,
            });
        };
        let manager = record
            .undo_manager
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        Ok(UndoRedoState {
            can_undo: manager.can_undo(),
            can_redo: manager.can_redo(),
        })
    }

    pub async fn undo_board_async(
        &self,
        board_id: &str,
    ) -> Result<
        (
            UndoRedoResult,
            fsd_contract::BoardDelta,
            Option<(PathBuf, BoardMeta, BoardDocument, LoroDoc)>,
        ),
        String,
    > {
        self.apply_undo_or_redo_async(board_id, false).await
    }

    pub async fn redo_board_async(
        &self,
        board_id: &str,
    ) -> Result<
        (
            UndoRedoResult,
            fsd_contract::BoardDelta,
            Option<(PathBuf, BoardMeta, BoardDocument, LoroDoc)>,
        ),
        String,
    > {
        self.apply_undo_or_redo_async(board_id, true).await
    }

    async fn apply_undo_or_redo_async(
        &self,
        board_id: &str,
        is_redo: bool,
    ) -> Result<
        (
            UndoRedoResult,
            fsd_contract::BoardDelta,
            Option<(PathBuf, BoardMeta, BoardDocument, LoroDoc)>,
        ),
        String,
    > {
        validate_board_id(board_id)?;
        let mut guard = self.boards.write().await;
        let record = self.ensure_board_record_mut(&mut guard, board_id)?;
        let before_vv = record.doc.oplog_vv();
        let prev_nodes = record.document.nodes.clone();

        let (applied, can_undo, can_redo) = {
            let mut manager = record
                .undo_manager
                .lock()
                .unwrap_or_else(|e| e.into_inner());
            let did_apply = if is_redo {
                manager.redo()
            } else {
                manager.undo()
            }
            .map_err(|e| e.to_string())?;
            (did_apply, manager.can_undo(), manager.can_redo())
        };

        let mut delta = fsd_contract::BoardDelta::default();
        if applied {
            let next_nodes = read_nodes_from_loro_doc(&record.doc);
            delta = diff_nodes(&prev_nodes, &next_nodes).unwrap_or_default();
            record.document.nodes = next_nodes;
            record.meta.updated_at = now_iso_utc();
            record.dirty_offline = true;
            persist_wal_delta_since(record, &before_vv)?;
        }

        let snapshot = BoardSnapshot {
            meta: record.meta.clone(),
            nodes: record.document.nodes.clone(),
            snapshots: record.document.snapshots.clone(),
            tabs: record.document.tabs.clone(),
            active_tab_id: record.document.active_tab_id.clone(),
        };
        let has_changes =
            !delta.added.is_empty() || !delta.updated.is_empty() || !delta.removed_ids.is_empty();
        let persist_args = (applied || has_changes).then(|| persist_args_for_record(record));
        Ok((
            UndoRedoResult {
                snapshot,
                applied,
                can_undo,
                can_redo,
            },
            delta,
            persist_args,
        ))
    }
}

struct PendingWalWrite {
    loro_path: PathBuf,
    delta_bytes: Vec<u8>,
    doc: LoroDoc,
    wal_frames_after_append: usize,
}

fn prepare_wal_write_for_delta(
    record: &mut StoredBoardRecord,
    delta: &fsd_contract::BoardDelta,
) -> Result<Option<PendingWalWrite>, String> {
    let before_vv = record.doc.oplog_vv();
    sync_loro_delta_with_origin(
        &record.doc,
        delta,
        &record.document.nodes,
        ORIGIN_LOCAL,
    )?;
    let delta_bytes = record
        .doc
        .export(ExportMode::updates(&before_vv))
        .map_err(|e| e.to_string())?;
    if delta_bytes.is_empty() {
        return Ok(None);
    }
    record.wal_frames += 1;
    Ok(Some(PendingWalWrite {
        loro_path: record.board_dir.join("document.loro"),
        delta_bytes,
        doc: record.doc.clone(),
        wal_frames_after_append: record.wal_frames,
    }))
}

/// Persists a prepared WAL frame synchronously (intended for `spawn_blocking`).
/// Returns `Ok(true)` if the WAL was compacted into `document.loro` and `wal_frames` should reset.
fn flush_pending_wal_sync(pending: PendingWalWrite) -> Result<bool, String> {
    let wal_path = wal_path_for(&pending.loro_path);
    if !pending.loro_path.is_file() {
        save_doc_to_disk_sync(&pending.doc, &pending.loro_path).map_err(|e| e.to_string())?;
        return Ok(true);
    }
    append_wal_frame_sync(&wal_path, &pending.delta_bytes).map_err(|e| e.to_string())?;
    if should_compact_wal(&wal_path, pending.wal_frames_after_append) {
        save_doc_to_disk_sync(&pending.doc, &pending.loro_path).map_err(|e| e.to_string())?;
        return Ok(true);
    }
    Ok(false)
}

fn persist_wal_delta_since(
    record: &mut StoredBoardRecord,
    before_vv: &loro::VersionVector,
) -> Result<(), String> {
    let delta_bytes = record
        .doc
        .export(ExportMode::updates(before_vv))
        .map_err(|e| e.to_string())?;
    if delta_bytes.is_empty() {
        return Ok(());
    }
    let loro_path = record.board_dir.join("document.loro");
    let wal_path = wal_path_for(&loro_path);
    if !loro_path.is_file() {
        save_doc_to_disk_sync(&record.doc, &loro_path).map_err(|e| e.to_string())?;
        record.wal_frames = 0;
        return Ok(());
    }
    append_wal_frame_sync(&wal_path, &delta_bytes).map_err(|e| e.to_string())?;
    record.wal_frames += 1;
    if should_compact_wal(&wal_path, record.wal_frames) {
        save_doc_to_disk_sync(&record.doc, &loro_path).map_err(|e| e.to_string())?;
        record.wal_frames = 0;
    }
    Ok(())
}

fn commit_record_delta_wal_sync(
    record: &mut StoredBoardRecord,
    delta: &fsd_contract::BoardDelta,
) -> Result<(), String> {
    let before_vv = record.doc.oplog_vv();
    sync_loro_delta_with_origin(
        &record.doc,
        delta,
        &record.document.nodes,
        ORIGIN_LOCAL,
    )?;
    persist_wal_delta_since(record, &before_vv)
}

fn commit_record_wal_sync(record: &mut StoredBoardRecord) -> Result<(), String> {
    let before_vv = record.doc.oplog_vv();
    sync_loro_nodes_with_origin(&record.doc, &record.document.nodes, ORIGIN_LOCAL)?;
    persist_wal_delta_since(record, &before_vv)
}

fn apply_command_delta_to_record(
    record: &mut StoredBoardRecord,
    command: fsd_contract::BoardCommand,
) -> fsd_contract::BoardDelta {
    let mut delta = fsd_contract::BoardDelta::default();
    match command {
        fsd_contract::BoardCommand::CreateShape { node } => {
            if let Some(existing) = record.document.nodes.iter_mut().find(|n| n.id == node.id) {
                *existing = node.clone();
                delta.updated.push(node);
            } else {
                delta.added.push(node.clone());
                record.document.nodes.push(node);
            }
        }
        fsd_contract::BoardCommand::CreateShapes { nodes } => {
            // Tra theo id một lần để cả loạt không phải quét lại board cho từng khối.
            let mut index: HashMap<String, usize> = record
                .document
                .nodes
                .iter()
                .enumerate()
                .map(|(at, n)| (n.id.clone(), at))
                .collect();
            for node in nodes {
                if let Some(&at) = index.get(&node.id) {
                    record.document.nodes[at] = node.clone();
                    delta.updated.push(node);
                } else {
                    index.insert(node.id.clone(), record.document.nodes.len());
                    delta.added.push(node.clone());
                    record.document.nodes.push(node);
                }
            }
        }
        fsd_contract::BoardCommand::CommitTransform { transforms } => {
            if transforms.len() > 4 {
                let by_id: HashMap<&str, &fsd_contract::ShapeTransform> =
                    transforms.iter().map(|t| (t.id.as_str(), t)).collect();
                for node in &mut record.document.nodes {
                    if let Some(t) = by_id.get(node.id.as_str()) {
                        node.x = t.x;
                        node.y = t.y;
                        node.width = t.width;
                        node.height = t.height;
                        node.rotation = t.rotation;
                        if let Some(name) = &t.name {
                            node.name = name.clone();
                        }
                        if let Some(text) = &t.text {
                            node.text = Some(text.clone());
                        }
                        delta.updated.push(node.clone());
                    }
                }
            } else {
                for t in transforms {
                    if let Some(node) = record.document.nodes.iter_mut().find(|n| n.id == t.id) {
                        node.x = t.x;
                        node.y = t.y;
                        node.width = t.width;
                        node.height = t.height;
                        node.rotation = t.rotation;
                        if let Some(name) = &t.name {
                            node.name = name.clone();
                        }
                        if let Some(text) = &t.text {
                            node.text = Some(text.clone());
                        }
                        delta.updated.push(node.clone());
                    }
                }
            }
        }
            fsd_contract::BoardCommand::UpdateProps { id, patch } => {
                if let Some(node) = record.document.nodes.iter_mut().find(|n| n.id == id) {
                    if let Some(locked) = patch.locked {
                        node.locked = locked;
                    }
                    if let Some(visible) = patch.visible {
                        node.visible = visible;
                    }
                    if let Some(name) = patch.name {
                        node.name = name;
                    }
                    if let Some(text) = patch.text {
                        node.text = text;
                    }
                    if let Some(asset_ref) = patch.asset_ref {
                        node.asset_ref = asset_ref;
                    }
                    if let Some(style) = patch.style {
                        if let Some(fill) = style.fill {
                            node.style.fill = fill;
                        }
                        if let Some(v) = style.gradient_enabled {
                            node.style.gradient_enabled = v;
                        }
                        if let Some(v) = style.gradient_direction {
                            node.style.gradient_direction = Some(v);
                        }
                        if let Some(v) = style.gradient_color {
                            node.style.gradient_color = v;
                        }
                        if let Some(v) = style.stroke {
                            node.style.stroke = v;
                        }
                        if let Some(v) = style.stroke_style {
                            node.style.stroke_style = Some(v);
                        }
                        if let Some(v) = style.stroke_width {
                            node.style.stroke_width = v;
                        }
                        if let Some(v) = style.border_radius {
                            node.style.border_radius = v;
                        }
                        if let Some(v) = style.shadow {
                            node.style.shadow = v;
                        }
                        if let Some(v) = style.shadow_direction {
                            node.style.shadow_direction = Some(v);
                        }
                        if let Some(v) = style.sketch {
                            node.style.sketch = v;
                        }
                        if let Some(v) = style.font_family {
                            node.style.font_family = Some(v);
                        }
                        if let Some(v) = style.font_size {
                            node.style.font_size = v;
                        }
                        if let Some(v) = style.font_bold {
                            node.style.font_bold = v;
                        }
                        if let Some(v) = style.font_italic {
                            node.style.font_italic = v;
                        }
                        if let Some(v) = style.text_underline {
                            node.style.text_underline = v;
                        }
                        if let Some(v) = style.text_strikethrough {
                            node.style.text_strikethrough = v;
                        }
                        if let Some(v) = style.text_align {
                            node.style.text_align = Some(v);
                        }
                        if let Some(v) = style.vertical_align {
                            node.style.vertical_align = Some(v);
                        }
                        if let Some(v) = style.word_wrap {
                            node.style.word_wrap = Some(v);
                        }
                        if let Some(v) = style.color {
                            node.style.color = v;
                        }
                        if let Some(v) = style.text_bg_color {
                            node.style.text_bg_color = v;
                        }
                        if let Some(v) = style.text_border_color {
                            node.style.text_border_color = v;
                        }
                        if let Some(v) = style.flip_h {
                            node.style.flip_h = v;
                        }
                        if let Some(v) = style.flip_v {
                            node.style.flip_v = v;
                        }
                        if let Some(v) = style.opacity {
                            node.style.opacity = v;
                        }
                    }
                    delta.updated.push(node.clone());
                }
            }
            fsd_contract::BoardCommand::DeleteShapes { ids } => {
                let id_set: std::collections::HashSet<&str> =
                    ids.iter().map(String::as_str).collect();
                record.document.nodes.retain(|n| {
                    if id_set.contains(n.id.as_str()) {
                        delta.removed_ids.push(n.id.clone());
                        false
                    } else {
                        true
                    }
                });
            }
            fsd_contract::BoardCommand::ReorderLayer { id, z_index } => {
                if let Some(node) = record.document.nodes.iter_mut().find(|n| n.id == id) {
                    node.z_index = z_index;
                    delta.updated.push(node.clone());
                }
            }
            fsd_contract::BoardCommand::Group { ids, group_id } => {
                let gid = group_id.unwrap_or_else(|| "group-1".to_string());
                let id_set: std::collections::HashSet<&str> =
                    ids.iter().map(String::as_str).collect();
                for node in &mut record.document.nodes {
                    if id_set.contains(node.id.as_str()) {
                        node.group_id = Some(gid.clone());
                        delta.updated.push(node.clone());
                    }
                }
            }
            fsd_contract::BoardCommand::Ungroup { group_id } => {
                for node in &mut record.document.nodes {
                    if node.group_id.as_deref() == Some(group_id.as_str()) {
                        node.group_id = None;
                        delta.updated.push(node.clone());
                    }
                }
            }
        }

        delta
    }

fn apply_command_to_record(
    record: &mut StoredBoardRecord,
    command: fsd_contract::BoardCommand,
) -> (BoardSnapshot, fsd_contract::BoardDelta) {
    let delta = apply_command_delta_to_record(record, command);
    let snapshot = BoardSnapshot {
        meta: record.meta.clone(),
        nodes: record.document.nodes.clone(),
        snapshots: record.document.snapshots.clone(),
        tabs: record.document.tabs.clone(),
        active_tab_id: record.document.active_tab_id.clone(),
    };
    (snapshot, delta)
}

impl AppState {
    pub async fn build_fsd_bundle(&self, board_id: &str) -> Result<FsdBundle, ArchiveError> {
        if board_id.trim().is_empty() {
            return Err(ArchiveError::InvalidPath("board_id không được rỗng".into()));
        }

        if let Some(record) = self.boards.read().await.get(board_id).cloned() {
            return Ok(FsdBundle {
                meta: record.meta,
                document: record.document,
                asset_roots: vec![record.board_dir, self.data_root.clone()],
            });
        }

        let board_dir = self.data_root.join("boards").join(board_id);
        let manifest_path = board_dir.join("manifest.json");
        let document_path = board_dir.join("document.json");

        if manifest_path.is_file() && document_path.is_file() {
            let manifest_raw = std::fs::read_to_string(&manifest_path).map_err(ArchiveError::from)?;
            let document_raw = std::fs::read_to_string(&document_path).map_err(ArchiveError::from)?;
            let meta: BoardMeta = serde_json::from_str(&manifest_raw)
                .map_err(|err| ArchiveError::Io(format!("Manifest JSON lỗi: {err}")))?;
            let document: BoardDocument = serde_json::from_str(&document_raw)
                .map_err(|err| ArchiveError::Io(format!("Document JSON lỗi: {err}")))?;

            return Ok(FsdBundle {
                meta,
                document,
                asset_roots: vec![board_dir, self.data_root.clone()],
            });
        }

        Err(ArchiveError::Io(format!("Board not found: {board_id}")))
    }
}

const LEGACY_PLACEHOLDER_TIMESTAMP: &str = "2026-12-24T00:00:00Z";

fn format_system_time_iso_utc(time: SystemTime) -> String {
    let secs = time
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let days = (secs / 86_400) as i64;
    let secs_of_day = secs % 86_400;
    let hour = secs_of_day / 3_600;
    let minute = (secs_of_day % 3_600) / 60;
    let second = secs_of_day % 60;

    // Howard Hinnant's civil_from_days (proleptic Gregorian calendar, UTC).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let mut year = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    if month <= 2 {
        year += 1;
    }

    format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}Z")
}

fn now_iso_utc() -> String {
    format_system_time_iso_utc(SystemTime::now())
}

fn latest_board_mtime_iso(board_dir: &Path) -> Option<String> {
    let candidates = ["document.json", "document.loro", "manifest.json"];
    candidates
        .iter()
        .filter_map(|name| fs::metadata(board_dir.join(name)).ok()?.modified().ok())
        .max()
        .map(format_system_time_iso_utc)
}

fn resolve_legacy_meta_timestamps(board_dir: &Path, meta: &mut BoardMeta) {
    let is_legacy_created = meta.created_at.trim() == LEGACY_PLACEHOLDER_TIMESTAMP;
    let is_legacy_updated = meta.updated_at.trim() == LEGACY_PLACEHOLDER_TIMESTAMP;
    if !is_legacy_created && !is_legacy_updated {
        return;
    }
    let Some(fallback) = latest_board_mtime_iso(board_dir) else {
        return;
    };
    if is_legacy_updated {
        meta.updated_at = fallback.clone();
    }
    if is_legacy_created {
        meta.created_at = if is_legacy_updated {
            fallback
        } else {
            meta.updated_at.clone()
        };
    }
}

fn build_default_board_record(data_root: &Path, board_id: &str) -> StoredBoardRecord {
    let board_dir = data_root.join("boards").join(board_id);
    let now = now_iso_utc();
    let meta = BoardMeta {
        id: board_id.to_string(),
        title: "Untitled".to_string(),
        schema_version: CURRENT_SCHEMA_VERSION,
        app_version: env!("CARGO_PKG_VERSION").to_string(),
        created_at: now.clone(),
        updated_at: now,
    };
    let document = BoardDocument {
        nodes: Vec::new(),
        snapshots: Vec::new(),
        tabs: None,
        active_tab_id: None,
    };
    let doc = LoroDoc::new();
    let _ = sync_loro_from_document(&doc, &document);
    let undo_manager = create_board_undo_manager(&doc);
    StoredBoardRecord {
        meta,
        document,
        board_dir,
        doc,
        undo_manager,
        dirty_offline: false,
        wal_frames: 0,
    }
}

pub(crate) fn validate_board_id(board_id: &str) -> Result<(), String> {
    if board_id.trim().is_empty() {
        return Err("board_id không được rỗng".to_string());
    }
    if board_id.contains('/')
        || board_id.contains('\\')
        || board_id.contains("..")
        || board_id.contains('\0')
    {
        return Err("board_id không hợp lệ".to_string());
    }
    Ok(())
}

const MAX_BOARD_TITLE_LENGTH: usize = 100;
const FORBIDDEN_FILENAME_CHARS: &[char] = &['\\', '/', ':', '*', '?', '"', '<', '>', '|'];
const WINDOWS_RESERVED_NAMES: &[&str] = &[
    "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8",
    "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
];

fn is_windows_reserved_name(name: &str) -> bool {
    let stem = name.split('.').next().unwrap_or(name);
    WINDOWS_RESERVED_NAMES
        .iter()
        .any(|reserved| stem.eq_ignore_ascii_case(reserved))
}

fn normalize_board_title(raw: &str) -> Result<String, String> {
    let base_title = strip_fsd_suffix(raw);
    if base_title.is_empty() {
        return Err("Tên file không được để trống.".to_string());
    }
    if base_title.chars().count() > MAX_BOARD_TITLE_LENGTH {
        return Err("Tên file không được vượt quá 100 ký tự.".to_string());
    }
    if base_title == "."
        || base_title == ".."
        || base_title.ends_with('.')
        || base_title
            .chars()
            .any(|ch| ch.is_control() || FORBIDDEN_FILENAME_CHARS.contains(&ch))
        || is_windows_reserved_name(base_title)
    {
        return Err("Tên file không được chứa ký tự đặc biệt.".to_string());
    }
    Ok(base_title.to_string())
}

fn ensure_unique_board_title(
    boards: &HashMap<String, StoredBoardRecord>,
    board_id: &str,
    base_title: &str,
) -> Result<(), String> {
    let candidate = base_title.to_lowercase();
    for (id, record) in boards {
        if id == board_id {
            continue;
        }
        let existing = strip_fsd_suffix(&record.meta.title).to_lowercase();
        if existing == candidate {
            return Err(format!("Tên file \"{base_title}.fsd\" đã tồn tại."));
        }
    }
    Ok(())
}

fn write_file_atomic(path: &Path, content: &str) -> Result<(), String> {
    write_bytes_atomic_durable(path, content.as_bytes(), false).map_err(|e| e.to_string())
}

fn persist_manifest(board_dir: &Path, meta: &BoardMeta) -> Result<(), String> {
    let json = serde_json::to_string_pretty(meta).map_err(|e| e.to_string())?;
    write_file_atomic(&board_dir.join("manifest.json"), &json)
}

pub(crate) fn persist_board_files(
    board_dir: &Path,
    meta: &BoardMeta,
    document: &BoardDocument,
) -> Result<(), String> {
    persist_manifest(board_dir, meta)?;
    let doc_json = serde_json::to_string(document).map_err(|e| e.to_string())?;
    write_file_atomic(&board_dir.join("document.json"), &doc_json)
}

/// Immediately persists board JSON files and compact Loro snapshot atomically.
pub(crate) async fn persist_args_now(
    board_dir: PathBuf,
    meta: BoardMeta,
    document: BoardDocument,
    doc: LoroDoc,
) -> Result<(), String> {
    let loro_path = board_dir.join("document.loro");
    tokio::task::spawn_blocking(move || persist_board_files(&board_dir, &meta, &document))
        .await
        .map_err(|err| err.to_string())??;
    save_doc_to_disk(&doc, &loro_path)
        .await
        .map_err(|err| err.to_string())
}

fn read_nodes_from_loro_doc(doc: &LoroDoc) -> Vec<fsd_contract::ShapeNode> {
    let nodes_map = doc.get_map("nodes");
    if nodes_map.is_empty() {
        return Vec::new();
    }
    let mut nodes: Vec<fsd_contract::ShapeNode> = Vec::new();
    let deep = nodes_map.get_deep_value();
    if let Ok(serde_json::Value::Object(map)) = serde_json::to_value(deep) {
        for (_id, val) in map {
            if let Ok(node) = serde_json::from_value::<fsd_contract::ShapeNode>(val) {
                nodes.push(node);
            }
        }
    }
    nodes.sort_by(|a, b| a.z_index.cmp(&b.z_index).then_with(|| a.id.cmp(&b.id)));
    nodes
}

fn read_document_from_loro_doc(doc: &LoroDoc) -> Option<(BoardDocument, bool)> {
    // 1. Ưu tiên schema mergeable dùng chung với FSDCore (`nodes`, `snapshots`, `meta`)
    let nodes_has_entries = !doc.get_map("nodes").is_empty();
    let nodes = read_nodes_from_loro_doc(doc);

    let snaps_map = doc.get_map("snapshots");
    let mut snapshots: Vec<fsd_contract::DocumentSnapshot> = Vec::new();
    let snaps_has_entries = !snaps_map.is_empty();
    if snaps_has_entries {
        let deep = snaps_map.get_deep_value();
        if let Ok(serde_json::Value::Object(map)) = serde_json::to_value(deep) {
            for (_id, val) in map {
                if let Ok(snap) = serde_json::from_value::<fsd_contract::DocumentSnapshot>(val) {
                    snapshots.push(snap);
                }
            }
        }
        snapshots.sort_by(|a, b| a.created_at.cmp(&b.created_at).then_with(|| a.id.cmp(&b.id)));
    }

    let meta_map = doc.get_map("meta");
    let active_tab_id = meta_map
        .get("activeTabId")
        .and_then(|v| v.as_value().and_then(|lv| lv.as_string()).map(|s| s.as_str().to_string()))
        .filter(|s| !s.is_empty());
    let tabs = meta_map
        .get("tabsMeta")
        .and_then(|v| v.as_value().cloned())
        .and_then(|lv| serde_json::to_value(lv).ok())
        .and_then(|val| serde_json::from_value::<Vec<fsd_contract::TabFile>>(val).ok());

    if nodes_has_entries || snaps_has_entries || active_tab_id.is_some() || tabs.is_some() {
        return Some((
            BoardDocument {
                nodes,
                snapshots,
                tabs,
                active_tab_id,
            },
            false,
        ));
    }

    // 2. Fallback đọc schema cũ (`document.payload`) để migrate không mất dữ liệu
    let legacy_deep = doc.get_map("document").get_deep_value();
    let legacy_val = serde_json::to_value(legacy_deep).ok()?;
    let payload = legacy_val.get("payload")?.clone();
    let document: BoardDocument = serde_json::from_value(payload).ok()?;
    Some((document, true))
}

fn recovery_warnings_for_board(
    board_id: &str,
    recovered: &fsd_core::utils::RecoveredLoroDoc,
) -> Vec<StorageWarning> {
    let mut warnings = Vec::new();
    if recovered.source == LoadSource::Backup {
        warnings.push(StorageWarning {
            board_id: board_id.to_string(),
            kind: StorageWarningKind::RecoveredFromBackup,
            message: "Tệp chính bị lỗi, bảng đã được khôi phục từ bản dự phòng (.bak).".to_string(),
            detail: None,
        });
    }
    if recovered.wal_frames_replayed > 0 {
        fsd_core::utils::log_info(&format!(
            "[recovery] board '{board_id}': đã khôi phục {} frame hợp lệ từ WAL",
            recovered.wal_frames_replayed
        ));
    }
    if recovered.wal_truncated {
        warnings.push(StorageWarning {
            board_id: board_id.to_string(),
            kind: StorageWarningKind::WalTruncated,
            message: "Phần cuối nhật ký WAL bị cắt do tắt đột ngột; đã giữ lại toàn bộ dữ liệu hợp lệ trước đó.".to_string(),
            detail: None,
        });
    }
    if !recovered.quarantined_paths.is_empty() {
        let names = recovered
            .quarantined_paths
            .iter()
            .filter_map(|p| p.file_name().and_then(|n| n.to_str()))
            .collect::<Vec<_>>()
            .join(", ");
        warnings.push(StorageWarning {
            board_id: board_id.to_string(),
            kind: StorageWarningKind::CorruptQuarantined,
            message: "Đã cách ly tệp bị hỏng để tránh ghi đè mất dữ liệu.".to_string(),
            detail: Some(names),
        });
    }
    warnings
}

fn try_load_document_from_loro_with_recovery(
    loro_path: &Path,
    board_id: &str,
) -> Result<Option<(LoroDoc, BoardDocument, Vec<StorageWarning>)>, String> {
    let recovered = load_loro_doc_with_recovery(loro_path).map_err(|e| e.to_string())?;
    let warnings = recovery_warnings_for_board(board_id, &recovered);
    if recovered.source == LoadSource::Empty && recovered.wal_frames_replayed == 0 {
        return Ok(None);
    }
    let Some((document, is_legacy)) = read_document_from_loro_doc(&recovered.doc) else {
        return Ok(None);
    };
    if is_legacy {
        let _ = sync_loro_from_document(&recovered.doc, &document);
    }
    if recovered.needs_compaction || is_legacy {
        let _ = save_doc_to_disk_sync(&recovered.doc, loro_path);
    }
    Ok(Some((recovered.doc, document, warnings)))
}

type LoadBoardRecordResult =
    Result<(Option<StoredBoardRecord>, Vec<StorageWarning>), (String, Vec<StorageWarning>)>;

fn load_board_record_from_disk(data_root: &Path, board_id: &str) -> LoadBoardRecordResult {
    if let Err(err) = validate_board_id(board_id) {
        return Err((err, Vec::new()));
    }
    let board_dir = data_root.join("boards").join(board_id);
    let manifest_path = board_dir.join("manifest.json");
    let document_path = board_dir.join("document.json");
    let loro_path = board_dir.join("document.loro");
    let bak_path = fsd_core::utils::backup_path_for(&loro_path);
    let wal_path = fsd_core::utils::wal_path_for(&loro_path);
    let mut warnings = Vec::new();

    if let Ok(true) = recover_interrupted_asset_swap(&board_dir.join("assets")) {
        log_warn(&format!(
            "[recovery] đã khôi phục thư mục assets bị gián đoạn cho board '{board_id}'"
        ));
    }

    let has_loro_artifacts = loro_path.is_file() || bak_path.is_file() || wal_path.is_file();
    let has_manifest = manifest_path.is_file();
    let has_doc_json = document_path.is_file();

    if !has_loro_artifacts && !has_manifest && !has_doc_json {
        return Ok((None, warnings));
    }

    let mut meta: Option<BoardMeta> = None;
    if has_manifest {
        match fs::read_to_string(&manifest_path)
            .map_err(|e| e.to_string())
            .and_then(|raw| serde_json::from_str::<BoardMeta>(&raw).map_err(|e| e.to_string()))
        {
            Ok(mut parsed) => {
                resolve_legacy_meta_timestamps(&board_dir, &mut parsed);
                meta = Some(parsed);
            }
            Err(err) => {
                warnings.push(StorageWarning {
                    board_id: board_id.to_string(),
                    kind: StorageWarningKind::ManifestCorrupt,
                    message: "Tệp thông tin bảng (manifest.json) bị lỗi định dạng.".to_string(),
                    detail: Some(err.clone()),
                });
                if !has_loro_artifacts && !has_doc_json {
                    return Err((
                        format!("Không thể mở bảng '{board_id}' vì manifest.json bị lỗi: {err}"),
                        warnings,
                    ));
                }
            }
        }
    }

    let resolved_meta = meta.unwrap_or_else(|| {
        let mut fallback = build_default_board_record(data_root, board_id).meta;
        if let Some(mtime) = latest_board_mtime_iso(&board_dir) {
            fallback.created_at = mtime.clone();
            fallback.updated_at = mtime;
        }
        resolve_legacy_meta_timestamps(&board_dir, &mut fallback);
        fallback
    });

    // Chuỗi khôi phục spec 3A:
    // 1. Ưu tiên nạp `document.loro` (+ WAL, fallback `.bak`) để giữ nguyên lịch sử OpLog/VersionVector.
    let mut loro_err_msg: Option<String> = None;
    if has_loro_artifacts {
        match load_loro_doc_with_recovery(&loro_path) {
            Ok(recovered) => {
                warnings.extend(recovery_warnings_for_board(board_id, &recovered));
                if let Some((document, is_legacy)) = read_document_from_loro_doc(&recovered.doc) {
                    if is_legacy {
                        let _ = sync_loro_from_document(&recovered.doc, &document);
                    }
                    let (doc, compacted_shallow) = compact_loro_shallow_if_needed(
                        recovered.doc,
                        SHALLOW_SNAPSHOT_OP_THRESHOLD,
                    );
                    if recovered.needs_compaction || is_legacy || compacted_shallow {
                        let _ = save_doc_to_disk_sync(&doc, &loro_path);
                    }
                    let _ = persist_board_files(&board_dir, &resolved_meta, &document);
                    let undo_manager = create_board_undo_manager(&doc);
                    return Ok((
                        Some(StoredBoardRecord {
                            meta: resolved_meta,
                            document,
                            board_dir,
                            doc,
                            undo_manager,
                            dirty_offline: false,
                            wal_frames: 0,
                        }),
                        warnings,
                    ));
                }
            }
            Err(err) => {
                loro_err_msg = Some(err.to_string());
                warnings.push(StorageWarning {
                    board_id: board_id.to_string(),
                    kind: StorageWarningKind::CorruptQuarantined,
                    message: "Tệp snapshot Loro bị hỏng, đang thử khôi phục từ document.json."
                        .to_string(),
                    detail: Some(err.to_string()),
                });
            }
        }
    }

    // 2. Fallback chỉ cho board local: `document.json` + cảnh báo UI.
    if has_doc_json {
        match fs::read_to_string(&document_path)
            .map_err(|e| e.to_string())
            .and_then(|raw| serde_json::from_str::<BoardDocument>(&raw).map_err(|e| e.to_string()))
        {
            Ok(document) => {
                let doc = LoroDoc::new();
                if let Err(err) = sync_loro_from_document(&doc, &document) {
                    return Err((err, warnings));
                }
                if loro_err_msg.is_some() || !loro_path.is_file() {
                    let _ = save_doc_to_disk_sync(&doc, &loro_path);
                }
                let undo_manager = create_board_undo_manager(&doc);
                return Ok((
                    Some(StoredBoardRecord {
                        meta: resolved_meta,
                        document,
                        board_dir,
                        doc,
                        undo_manager,
                        dirty_offline: false,
                        wal_frames: 0,
                    }),
                    warnings,
                ));
            }
            Err(doc_err) => {
                let detail = match loro_err_msg {
                    Some(loro_err) => format!("Loro: {loro_err}; document.json: {doc_err}"),
                    None => format!("document.json: {doc_err}"),
                };
                return Err((
                    format!(
                        "Không thể mở bảng '{board_id}' vì dữ liệu đã bị hỏng (đã chặn ghi đè để bảo vệ dữ liệu). Chi tiết: {detail}"
                    ),
                    warnings,
                ));
            }
        }
    }

    // 3. Nếu tất cả đều hỏng và không có document.json -> chặn mở board, trả Err rõ ràng.
    if let Some(loro_err) = loro_err_msg {
        return Err((
            format!(
                "Không thể mở bảng '{board_id}' vì cả bản chính và bản dự phòng đều bị hỏng: {loro_err}"
            ),
            warnings,
        ));
    }

    Ok((None, warnings))
}

impl Default for AppState {
    fn default() -> Self {
        let fallback_root = std::env::current_dir()
            .unwrap_or_else(|_| PathBuf::from("."))
            .join(".fsd-data");
        let state = Self::new(fallback_root);
        let now = now_iso_utc();
        let default_meta = BoardMeta {
            id: "default".to_string(),
            title: "Untitled Board".to_string(),
            schema_version: CURRENT_SCHEMA_VERSION,
            app_version: env!("CARGO_PKG_VERSION").to_string(),
            created_at: now.clone(),
            updated_at: now,
        };
        let default_doc = BoardDocument {
            nodes: Vec::new(),
            snapshots: Vec::new(),
            tabs: None,
            active_tab_id: None,
        };
        if let Ok(mut guard) = state.boards.try_write() {
            let board_dir = state.data_root.join("boards").join(&default_meta.id);
            let doc = LoroDoc::new();
            let _ = sync_loro_from_document(&doc, &default_doc);
            let undo_manager = create_board_undo_manager(&doc);
            guard.insert(
                default_meta.id.clone(),
                StoredBoardRecord {
                    meta: default_meta,
                    document: default_doc,
                    board_dir,
                    doc,
                    undo_manager,
                    dirty_offline: false,
                    wal_frames: 0,
                },
            );
        }
        state
    }
}

// Lỗi IPC trả về cho Frontend khi xuất `.fsd` thất bại.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase", tag = "kind")]
pub enum ExportFsdError {
    Contract { message: String },
    Io { message: String },
}

impl From<ArchiveError> for ExportFsdError {
    fn from(err: ArchiveError) -> Self {
        Self::Io {
            message: err.to_string(),
        }
    }
}

impl From<ContractError> for ExportFsdError {
    fn from(err: ContractError) -> Self {
        Self::Contract {
            message: err.to_string(),
        }
    }
}

fn sanitize_default_fsd_filename(raw: &str) -> String {
    let trimmed = raw.trim();
    let without_ext = trimmed
        .strip_suffix(".fsd")
        .or_else(|| trimmed.strip_suffix(".FSD"))
        .unwrap_or(trimmed);
    let cleaned: String = without_ext
        .chars()
        .map(|ch| match ch {
            '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => '-',
            _ => ch,
        })
        .collect();
    let base = cleaned.trim().trim_matches('.');
    if base.is_empty() {
        "Untitled.fsd".to_string()
    } else {
        format!("{base}.fsd")
    }
}

fn ensure_fsd_extension(mut path: PathBuf) -> PathBuf {
    let has_fsd_ext = path
        .extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("fsd"));
    if !has_fsd_ext {
        let mut name = path.file_name().unwrap_or_default().to_os_string();
        name.push(".fsd");
        path.set_file_name(name);
    }
    path
}

// Mở hộp thoại lưu file `.fsd` gốc của hệ điều hành và trả về đường dẫn đã chọn (hoặc `None` nếu hủy).
#[tauri::command]
pub async fn pick_save_fsd_path(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    default_name: String,
    board_id: Option<String>,
) -> Result<Option<String>, String> {
    use tauri_plugin_dialog::DialogExt;

    let linked_path = if let Some(ref id) = board_id {
        if let Some((renamed, new_title)) = state.reconcile_linked_fsd_path(id).await {
            let event = FsdSyncEvent {
                board_id: id.clone(),
                path: renamed.to_string_lossy().into_owned(),
                ok: true,
                error: None,
                title: new_title,
                renamed_from_finder: Some(true),
            };
            let _ = app.emit(&format!("fsd://board/{id}/fsd-sync"), event);
            Some(renamed)
        } else {
            state.get_linked_fsd_path(id).await.ok().flatten()
        }
    } else {
        None
    };

    let effective_default = if default_name.trim().is_empty() {
        linked_path
            .as_deref()
            .and_then(|p| p.file_name())
            .and_then(|n| n.to_str())
            .unwrap_or("Untitled.fsd")
            .to_string()
    } else {
        default_name
    };
    let file_name = sanitize_default_fsd_filename(&effective_default);
    let (tx, rx) = tokio::sync::oneshot::channel();
    let mut dialog = app
        .dialog()
        .file()
        .set_title("Lưu tệp .fsd")
        .add_filter("FSD", &["fsd"])
        .set_file_name(&file_name);
    if let Some(parent) = linked_path.as_deref().and_then(Path::parent) {
        if parent.is_dir() {
            dialog = dialog.set_directory(parent);
        }
    }
    dialog.save_file(move |picked| {
        let _ = tx.send(picked);
    });

    let picked = rx.await.map_err(|err| err.to_string())?;
    let Some(file_path) = picked else {
        return Ok(None);
    };
    let path = file_path
        .into_path()
        .map_err(|err| format!("Đường dẫn lưu không hợp lệ: {err}"))?;
    let final_path = ensure_fsd_extension(path);
    Ok(Some(final_path.to_string_lossy().into_owned()))
}

// Mở hộp thoại chọn file `.fsd` gốc của hệ điều hành và trả về đường dẫn đã chọn (hoặc `None` nếu hủy).
#[tauri::command]
pub async fn pick_open_fsd_path(app: tauri::AppHandle) -> Result<Option<String>, String> {
    use tauri_plugin_dialog::DialogExt;

    let (tx, rx) = tokio::sync::oneshot::channel();
    app.dialog()
        .file()
        .set_title("Mở tệp .fsd")
        .add_filter("FSD", &["fsd"])
        .pick_file(move |picked| {
            let _ = tx.send(picked);
        });

    let picked = rx.await.map_err(|err| err.to_string())?;
    let Some(file_path) = picked else {
        return Ok(None);
    };
    let path = file_path
        .into_path()
        .map_err(|err| format!("Đường dẫn tệp không hợp lệ: {err}"))?;
    Ok(Some(path.to_string_lossy().into_owned()))
}

fn export_error_message(err: &ExportFsdError) -> String {
    match err {
        ExportFsdError::Contract { message } | ExportFsdError::Io { message } => message.clone(),
    }
}

async fn write_board_fsd_archive(
    state: &AppState,
    board_id: &str,
    dest_path: PathBuf,
) -> Result<PathBuf, ExportFsdError> {
    let dest_path = ensure_fsd_extension(dest_path);
    let bundle = state
        .build_fsd_bundle(board_id)
        .await
        .map_err(|err| ExportFsdError::Io {
            message: err.to_string(),
        })?;

    let reference_assets = collect_referenced_assets(&bundle.document)?;
    let manifest_json = serialize_pretty(&bundle.meta)?;
    let document_json = serialize_pretty(&bundle.document)?;

    let out_path = dest_path.clone();
    // File I/O và nén ZIP chạy trong spawn_blocking để giữ nhịp phản hồi của Tauri.
    tauri::async_runtime::spawn_blocking(move || {
        let snapshot_files = bundle.read_snapshot_files();
        write_fsd_zip_atomic_with_snapshots(
            &out_path,
            &manifest_json,
            &document_json,
            &reference_assets,
            &snapshot_files,
            |entry| bundle.read_asset_bytes(entry),
        )
    })
    .await
    .map_err(|err| ExportFsdError::Io {
        message: err.to_string(),
    })??;

    Ok(dest_path)
}

// Lấy đường dẫn file `.fsd` đang liên kết với board (tự cập nhật nếu người dùng vừa đổi tên trong Finder).
#[tauri::command]
pub async fn get_linked_fsd_path(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    board_id: String,
) -> Result<Option<String>, String> {
    if let Some((renamed, new_title)) = state.reconcile_linked_fsd_path(&board_id).await {
        let path_str = renamed.to_string_lossy().into_owned();
        let event = FsdSyncEvent {
            board_id: board_id.clone(),
            path: path_str.clone(),
            ok: true,
            error: None,
            title: new_title.clone(),
            renamed_from_finder: Some(true),
        };
        let _ = app.emit(&format!("fsd://board/{board_id}/fsd-sync"), event);
        if let Some(title) = new_title {
            if let Some(room_state) = app.try_state::<crate::commands::p2p::P2pRoomState>() {
                let room_state = room_state.inner().clone();
                tauri::async_runtime::spawn(async move {
                    crate::commands::p2p::broadcast_board_title(room_state, board_id, title).await;
                });
            }
        }
        return Ok(Some(path_str));
    }
    state
        .get_linked_fsd_path(&board_id)
        .await
        .map(|opt| opt.map(|path| path.to_string_lossy().into_owned()))
}

// Xuất board hiện tại ra tệp `.fsd` (ZIP) trên luồng blocking, đồng bộ tên board theo tên file và liên kết auto-sync.
#[tauri::command]
pub async fn export_fsd_archive(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    board_id: String,
    dest_path: PathBuf,
) -> Result<(), ExportFsdError> {
    // Hủy mọi tác vụ auto-sync đang debounce để tránh ghi đè dữ liệu cũ.
    let _gen = state.next_sync_generation(&board_id);
    let normalized_dest = ensure_fsd_extension(dest_path);
    let next_title = title_from_fsd_path(&normalized_dest);
    let renamed_meta = if let Some(ref title) = next_title {
        state
            .rename_board_if_changed_async(&board_id, title)
            .await
            .map_err(|message| ExportFsdError::Io { message })?
    } else {
        None
    };
    let written_path = write_board_fsd_archive(&state, &board_id, normalized_dest).await?;
    let path_str = written_path.to_string_lossy().into_owned();
    state
        .set_linked_fsd_path(&board_id, written_path)
        .await
        .map_err(|message| ExportFsdError::Io { message })?;

    let event = FsdSyncEvent {
        board_id: board_id.clone(),
        path: path_str,
        ok: true,
        error: None,
        title: renamed_meta.as_ref().map(|m| m.title.clone()).or(next_title),
        renamed_from_finder: None,
    };
    let _ = app.emit(&format!("fsd://board/{board_id}/fsd-sync"), event);
    if let Some(meta) = renamed_meta {
        if let Some(room_state) = app.try_state::<crate::commands::p2p::P2pRoomState>() {
            let room_state = room_state.inner().clone();
            tauri::async_runtime::spawn(async move {
                crate::commands::p2p::broadcast_board_title(room_state, board_id, meta.title).await;
            });
        }
    }
    Ok(())
}

fn serialize_pretty<T: Serialize>(value: &T) -> Result<String, ExportFsdError> {
    serde_json::to_string_pretty(value).map_err(|err| ExportFsdError::Io {
        message: err.to_string(),
    })
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", tag = "kind")]
pub enum OpenFsdError {
    Contract { message: String },
    Security { message: String },
    Io { message: String },
}

// Mở tệp `.fsd` an toàn; mặc định `CanEdit` cho mở local, RBAC ép khi vào Team Space.
#[tauri::command]
pub async fn open_fsd_archive(
    state: tauri::State<'_, AppState>,
    archive_path: PathBuf,
) -> Result<OpenFsdResult, OpenFsdError> {
    let linked_path = archive_path.clone();
    let storage_root = state.local_storage_root();
    let package = tauri::async_runtime::spawn_blocking(move || {
        extract_fsd_zip_staged(&archive_path, &storage_root)
    })
    .await
    .map_err(|err| OpenFsdError::Io {
        message: err.to_string(),
    })?
    .map_err(|err| match err {
        ImportError::Contract(c) => OpenFsdError::Contract {
            message: c.to_string(),
        },
        ImportError::Security(message) => OpenFsdError::Security { message },
        ImportError::Io(message) => OpenFsdError::Io { message },
    })?;

    if let Err(message) = validate_board_id(&package.meta.id) {
        let _ = fs::remove_dir_all(&package.staging_dir);
        return Err(OpenFsdError::Security { message });
    }

    // Đồng bộ tên board theo tên tệp `.fsd` thực tế trên đĩa (nếu người dùng đã đổi tên ngoài Finder).
    let mut meta = package.meta.clone();
    if let Some(file_title) = title_from_fsd_path(&linked_path) {
        if meta.title != file_title {
            meta.title = file_title;
        }
    }

    // Commit snapshot payloads trước khi commit_staged_assets_atomic xóa thư mục staging.
    if !package.staged_snapshots.is_empty() {
        let board_dir = state.local_storage_root().join("boards").join(&meta.id);
        let snaps_dir = board_dir.join("snapshots");
        if let Err(err) = fs::create_dir_all(&snaps_dir) {
            let _ = fs::remove_dir_all(&package.staging_dir);
            return Err(OpenFsdError::Io {
                message: err.to_string(),
            });
        }
        for (entry_key, staged_file) in &package.staged_snapshots {
            let Some(id) = entry_key
                .strip_prefix("snapshots/")
                .and_then(|name| name.strip_suffix(".json"))
            else {
                continue;
            };
            if validate_snapshot_id(id).is_err() {
                continue;
            }
            let bytes = match fs::read(staged_file) {
                Ok(b) => b,
                Err(err) => {
                    let _ = fs::remove_dir_all(&package.staging_dir);
                    return Err(OpenFsdError::Io {
                        message: err.to_string(),
                    });
                }
            };
            if serde_json::from_slice::<SnapshotPayloadFile>(&bytes).is_err() {
                log_warn(&format!(
                    "[fsd] bỏ qua payload snapshot không hợp lệ khi mở .fsd: {entry_key}"
                ));
                continue;
            }
            if let Err(err) =
                write_bytes_atomic_durable(&snapshot_payload_path(&board_dir, id), &bytes, false)
            {
                let _ = fs::remove_dir_all(&package.staging_dir);
                return Err(OpenFsdError::Io {
                    message: err.to_string(),
                });
            }
        }
    }

    // Commit asset + lưu board record vào AppState.
    let board_assets_dir = state.boards_assets_dir(&meta.id);
    fsd_core::core::FSDCore::commit_staged_assets_atomic(&package, &board_assets_dir)
        .map_err(|err| OpenFsdError::Io {
            message: err.to_string(),
        })?;

    let snapshot = BoardSnapshot {
        meta: meta.clone(),
        nodes: package.document.nodes.clone(),
        snapshots: package.document.snapshots.clone(),
        tabs: package.document.tabs.clone(),
        active_tab_id: package.document.active_tab_id.clone(),
    };

    state
        .upsert_board(meta.clone(), package.document.clone())
        .await
        .map_err(|message| OpenFsdError::Io { message })?;

    state
        .set_linked_fsd_path(&meta.id, linked_path)
        .await
        .map_err(|message| OpenFsdError::Io { message })?;

    Ok(OpenFsdResult {
        snapshot,
        role: BoardAccessRole::CanEdit,
        missing_assets: package.missing_assets,
    })
}

#[tauri::command]
pub fn get_storage_warnings(state: tauri::State<'_, AppState>) -> Vec<StorageWarning> {
    state.get_storage_warnings()
}

#[tauri::command]
pub fn dismiss_storage_warning(
    state: tauri::State<'_, AppState>,
    board_id: String,
    kind: StorageWarningKind,
) -> bool {
    state.dismiss_storage_warning(&board_id, kind)
}

const MAX_SNAPSHOT_LABEL_CHARS: usize = 60;
const MAX_AUTO_SNAPSHOTS: usize = 20;
const SNAPSHOT_LABEL_TOO_LONG_MSG: &str = "Tên bản snapshot không được vượt quá 60 ký tự.";

static SNAPSHOT_SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SnapshotSummary {
    pub id: String,
    pub created_at: String,
    pub label: Option<String>,
    pub node_count: usize,
    pub is_auto: bool,
    pub has_payload: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SnapshotPayloadFile {
    nodes: Vec<fsd_contract::ShapeNode>,
    #[serde(default)]
    is_auto: bool,
}

fn validate_snapshot_id(snapshot_id: &str) -> Result<(), String> {
    if snapshot_id.is_empty()
        || snapshot_id.len() > 80
        || !snapshot_id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    {
        return Err("Mã bản snapshot không hợp lệ.".to_string());
    }
    Ok(())
}

fn normalize_snapshot_label(raw: Option<String>) -> Result<Option<String>, String> {
    let Some(text) = raw else {
        return Ok(None);
    };
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    if trimmed.chars().count() > MAX_SNAPSHOT_LABEL_CHARS {
        return Err(SNAPSHOT_LABEL_TOO_LONG_MSG.to_string());
    }
    Ok(Some(trimmed.to_string()))
}

fn snapshot_payload_path(board_dir: &Path, snapshot_id: &str) -> PathBuf {
    board_dir
        .join("snapshots")
        .join(format!("{snapshot_id}.json"))
}

fn next_snapshot_id() -> String {
    let millis = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis();
    let seq = SNAPSHOT_SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    format!("snap-{millis}-{seq}")
}

fn read_snapshot_payload(board_dir: &Path, snapshot_id: &str) -> Option<SnapshotPayloadFile> {
    let path = snapshot_payload_path(board_dir, snapshot_id);
    let raw = fs::read_to_string(path).ok()?;
    serde_json::from_str(&raw).ok()
}

fn write_snapshot_payload(
    board_dir: &Path,
    snapshot_id: &str,
    payload: &SnapshotPayloadFile,
) -> Result<(), String> {
    let dir = board_dir.join("snapshots");
    fs::create_dir_all(&dir).map_err(|e| format!("Không thể tạo thư mục snapshot: {e}"))?;
    let json = serde_json::to_string(payload).map_err(|e| e.to_string())?;
    write_file_atomic(&snapshot_payload_path(board_dir, snapshot_id), &json)
}

fn build_snapshot_summary(board_dir: &Path, entry: &fsd_contract::DocumentSnapshot) -> SnapshotSummary {
    match read_snapshot_payload(board_dir, &entry.id) {
        Some(payload) => SnapshotSummary {
            id: entry.id.clone(),
            created_at: entry.created_at.clone(),
            label: entry.label.clone(),
            node_count: payload.nodes.len(),
            is_auto: payload.is_auto,
            has_payload: true,
        },
        None => SnapshotSummary {
            id: entry.id.clone(),
            created_at: entry.created_at.clone(),
            label: entry.label.clone(),
            node_count: 0,
            is_auto: entry.label.is_none(),
            has_payload: false,
        },
    }
}

fn persist_args_for_record(
    record: &StoredBoardRecord,
) -> (PathBuf, BoardMeta, BoardDocument, LoroDoc) {
    (
        record.board_dir.clone(),
        record.meta.clone(),
        record.document.clone(),
        record.doc.clone(),
    )
}

fn build_room_snapshot_record(
    entry: &fsd_contract::DocumentSnapshot,
    payload: &SnapshotPayloadFile,
    tab_id: Option<String>,
) -> fsd_core::core::RoomSnapshotRecord {
    let nodes = payload
        .nodes
        .iter()
        .filter_map(|n| serde_json::to_value(n).ok())
        .collect();
    fsd_core::core::RoomSnapshotRecord {
        id: entry.id.clone(),
        tab_id,
        created_at: entry.created_at.clone(),
        label: entry.label.clone(),
        is_auto: payload.is_auto,
        nodes,
    }
}

fn prune_excess_auto_snapshots(record: &mut StoredBoardRecord) -> Vec<String> {
    let mut auto_indices: Vec<usize> = record
        .document
        .snapshots
        .iter()
        .enumerate()
        .filter_map(|(idx, snap)| {
            let payload = read_snapshot_payload(&record.board_dir, &snap.id)?;
            (payload.is_auto && snap.label.is_none()).then_some(idx)
        })
        .collect();

    if auto_indices.len() <= MAX_AUTO_SNAPSHOTS {
        return Vec::new();
    }

    let remove_count = auto_indices.len() - MAX_AUTO_SNAPSHOTS;
    auto_indices.truncate(remove_count);
    let mut pruned_ids = Vec::with_capacity(remove_count);
    for idx in auto_indices.into_iter().rev() {
        let removed = record.document.snapshots.remove(idx);
        let _ = fs::remove_file(snapshot_payload_path(&record.board_dir, &removed.id));
        pruned_ids.push(removed.id);
    }
    pruned_ids
}

impl AppState {
    pub async fn list_snapshots_async(&self, board_id: &str) -> Result<Vec<SnapshotSummary>, String> {
        validate_board_id(board_id)?;
        let mut guard = self.boards.write().await;
        let record = self.ensure_board_record_mut(&mut guard, board_id)?;
        let mut items: Vec<SnapshotSummary> = record
            .document
            .snapshots
            .iter()
            .map(|entry| build_snapshot_summary(&record.board_dir, entry))
            .collect();
        items.sort_by(|a, b| b.created_at.cmp(&a.created_at).then_with(|| b.id.cmp(&a.id)));
        Ok(items)
    }

    /// Xuất toàn bộ snapshot cục bộ có payload của một board/tab để seed hoặc đồng bộ lên phòng P2P.
    pub async fn export_room_snapshot_records_async(
        &self,
        board_id: &str,
        tab_id: Option<String>,
    ) -> Vec<fsd_core::core::RoomSnapshotRecord> {
        if validate_board_id(board_id).is_err() {
            return Vec::new();
        }
        let mut guard = self.boards.write().await;
        let Ok(record) = self.ensure_board_record_mut(&mut guard, board_id) else {
            return Vec::new();
        };
        record
            .document
            .snapshots
            .iter()
            .filter_map(|entry| {
                let payload = read_snapshot_payload(&record.board_dir, &entry.id)?;
                Some(build_room_snapshot_record(entry, &payload, tab_id.clone()))
            })
            .collect()
    }

    /// Đồng bộ danh sách snapshot nhận từ phòng P2P xuống đĩa cục bộ (`snapshots/<id>.json` + `document.json`).
    /// Trả về `Some(summaries)` chỉ khi danh sách hoặc payload thực sự thay đổi.
    pub async fn apply_remote_snapshots_async(
        &self,
        board_id: &str,
        remote_snapshots: Vec<fsd_core::core::RoomSnapshotRecord>,
    ) -> Result<Option<Vec<SnapshotSummary>>, String> {
        validate_board_id(board_id)?;

        let mut valid_remote: Vec<fsd_core::core::RoomSnapshotRecord> =
            Vec::with_capacity(remote_snapshots.len());
        let mut seen_ids = std::collections::HashSet::new();
        for rec in remote_snapshots {
            if validate_snapshot_id(&rec.id).is_err() || !seen_ids.insert(rec.id.clone()) {
                continue;
            }
            valid_remote.push(rec);
        }
        valid_remote.sort_by(|a, b| a.created_at.cmp(&b.created_at).then_with(|| a.id.cmp(&b.id)));

        let next_entries: Vec<fsd_contract::DocumentSnapshot> = valid_remote
            .iter()
            .map(|rec| fsd_contract::DocumentSnapshot {
                id: rec.id.clone(),
                created_at: rec.created_at.clone(),
                label: rec.label.clone(),
            })
            .collect();

        let (board_dir, missing_ids) = {
            let mut guard = self.boards.write().await;
            let record = self.ensure_board_record_mut(&mut guard, board_id)?;
            if record.dirty_offline {
                return Ok(None);
            }
            let mut prev_sorted = record.document.snapshots.clone();
            prev_sorted.sort_by(|a, b| a.created_at.cmp(&b.created_at).then_with(|| a.id.cmp(&b.id)));

            let missing: std::collections::HashSet<String> = next_entries
                .iter()
                .filter(|entry| !snapshot_payload_path(&record.board_dir, &entry.id).is_file())
                .map(|entry| entry.id.clone())
                .collect();

            if prev_sorted == next_entries && missing.is_empty() {
                return Ok(None);
            }
            (record.board_dir.clone(), missing)
        };

        // Ghi trước mọi payload mới còn thiếu (ngoài lock) để nếu ghi đĩa lỗi giữa chừng thì không mất file cũ.
        if !missing_ids.is_empty() {
            for rec in valid_remote {
                if !missing_ids.contains(&rec.id) {
                    continue;
                }
                let mut nodes = Vec::with_capacity(rec.nodes.len());
                for raw_node in rec.nodes {
                    match serde_json::from_value::<fsd_contract::ShapeNode>(raw_node) {
                        Ok(node) => nodes.push(node),
                        Err(err) => {
                            log_warn(&format!(
                                "[fsd] bỏ qua node lỗi trong remote snapshot {}: {err}",
                                rec.id
                            ));
                        }
                    }
                }
                let payload = SnapshotPayloadFile {
                    nodes,
                    is_auto: rec.is_auto,
                };
                write_snapshot_payload(&board_dir, &rec.id, &payload)?;
            }
        }

        let (summaries, obsolete_ids, persist_args) = {
            let mut guard = self.boards.write().await;
            let record = self.ensure_board_record_mut(&mut guard, board_id)?;
            if record.dirty_offline {
                return Ok(None);
            }

            let next_id_set: std::collections::HashSet<&str> =
                next_entries.iter().map(|e| e.id.as_str()).collect();
            let obsolete: Vec<String> = record
                .document
                .snapshots
                .iter()
                .filter(|old| !next_id_set.contains(old.id.as_str()))
                .map(|old| old.id.clone())
                .collect();

            record.document.snapshots = next_entries;
            let _ = sync_loro_from_document(&record.doc, &record.document);

            let mut items: Vec<SnapshotSummary> = record
                .document
                .snapshots
                .iter()
                .map(|entry| build_snapshot_summary(&record.board_dir, entry))
                .collect();
            items.sort_by(|a, b| b.created_at.cmp(&a.created_at).then_with(|| b.id.cmp(&a.id)));

            (items, obsolete, persist_args_for_record(record))
        };

        // Chỉ xóa file payload cũ sau khi metadata mới đã cập nhật thành công.
        for old_id in obsolete_ids {
            let _ = fs::remove_file(snapshot_payload_path(&board_dir, &old_id));
        }

        let (board_dir, meta, document, doc) = persist_args;
        self.schedule_persist(board_id.to_string(), board_dir, meta, document, doc);
        self.schedule_sync_linked_fsd(board_id.to_string(), None);
        Ok(Some(summaries))
    }

    pub async fn create_snapshot_async(
        &self,
        board_id: &str,
        label: Option<String>,
        is_auto: bool,
    ) -> Result<
        (
            Option<SnapshotSummary>,
            Option<fsd_core::core::RoomSnapshotRecord>,
            Vec<String>,
            Option<(PathBuf, BoardMeta, BoardDocument, LoroDoc)>,
        ),
        String,
    > {
        validate_board_id(board_id)?;
        let clean_label = normalize_snapshot_label(label)?;
        let mut guard = self.boards.write().await;
        let record = self.ensure_board_record_mut(&mut guard, board_id)?;

        // Auto-snapshot skips saving duplicate state matching the most recent snapshot payload.
        if is_auto {
            if let Some(latest) = record.document.snapshots.last() {
                if let Some(prev_payload) = read_snapshot_payload(&record.board_dir, &latest.id) {
                    if prev_payload.nodes == record.document.nodes {
                        return Ok((None, None, Vec::new(), None));
                    }
                }
            }
        }

        let id = next_snapshot_id();
        let payload = SnapshotPayloadFile {
            nodes: record.document.nodes.clone(),
            is_auto,
        };
        write_snapshot_payload(&record.board_dir, &id, &payload)?;

        let entry = fsd_contract::DocumentSnapshot {
            id: id.clone(),
            created_at: now_iso_utc(),
            label: clean_label,
        };
        let room_record = build_room_snapshot_record(&entry, &payload, None);
        let summary = SnapshotSummary {
            id: entry.id.clone(),
            created_at: entry.created_at.clone(),
            label: entry.label.clone(),
            node_count: payload.nodes.len(),
            is_auto,
            has_payload: true,
        };
        record.document.snapshots.push(entry);
        let pruned_ids = if is_auto {
            prune_excess_auto_snapshots(record)
        } else {
            Vec::new()
        };
        sync_loro_from_document(&record.doc, &record.document)?;
        let persist_args = persist_args_for_record(record);
        Ok((Some(summary), Some(room_record), pruned_ids, Some(persist_args)))
    }

    pub async fn restore_snapshot_async(
        &self,
        board_id: &str,
        snapshot_id: &str,
    ) -> Result<
        (
            BoardSnapshot,
            fsd_contract::BoardDelta,
            Option<fsd_core::core::RoomSnapshotRecord>,
            Option<(PathBuf, BoardMeta, BoardDocument, LoroDoc)>,
        ),
        String,
    > {
        validate_board_id(board_id)?;
        validate_snapshot_id(snapshot_id)?;
        let mut guard = self.boards.write().await;
        let record = self.ensure_board_record_mut(&mut guard, board_id)?;

        let exists = record
            .document
            .snapshots
            .iter()
            .any(|entry| entry.id == snapshot_id);
        if !exists {
            return Err("Không tìm thấy bản snapshot đã chọn.".to_string());
        }
        let payload = read_snapshot_payload(&record.board_dir, snapshot_id)
            .ok_or_else(|| "Bản snapshot này chưa có dữ liệu cục bộ để khôi phục.".to_string())?;

        let prev_nodes = record.document.nodes.clone();
        let delta = diff_nodes(&prev_nodes, &payload.nodes).unwrap_or_default();
        let has_changes =
            !delta.added.is_empty() || !delta.updated.is_empty() || !delta.removed_ids.is_empty();

        let mut backup_room_record = None;
        if has_changes {
            // Save a safety checkpoint so accidental restores can always be reverted.
            let backup_id = next_snapshot_id();
            let backup_payload = SnapshotPayloadFile {
                nodes: prev_nodes,
                is_auto: true,
            };
            if write_snapshot_payload(&record.board_dir, &backup_id, &backup_payload).is_ok() {
                let backup_entry = fsd_contract::DocumentSnapshot {
                    id: backup_id,
                    created_at: now_iso_utc(),
                    label: Some("Trước khi khôi phục".to_string()),
                };
                backup_room_record =
                    Some(build_room_snapshot_record(&backup_entry, &backup_payload, None));
                record.document.snapshots.push(backup_entry);
            }

            record.document.nodes = payload.nodes;
            record.meta.updated_at = now_iso_utc();
            record.dirty_offline = true;
            // Commit safety backup metadata with ORIGIN_SYSTEM so local Undo reverts canvas nodes
            // without deleting the safety backup snapshot entry, then commit restored nodes with ORIGIN_LOCAL + WAL.
            sync_loro_non_nodes_with_origin(&record.doc, &record.document, ORIGIN_SYSTEM)?;
            commit_record_wal_sync(record)?;
        }

        let snapshot = BoardSnapshot {
            meta: record.meta.clone(),
            nodes: record.document.nodes.clone(),
            snapshots: record.document.snapshots.clone(),
            tabs: record.document.tabs.clone(),
            active_tab_id: record.document.active_tab_id.clone(),
        };
        let persist_args = has_changes.then(|| persist_args_for_record(record));
        Ok((snapshot, delta, backup_room_record, persist_args))
    }

    pub async fn delete_snapshot_async(
        &self,
        board_id: &str,
        snapshot_id: &str,
    ) -> Result<Option<(PathBuf, BoardMeta, BoardDocument, LoroDoc)>, String> {
        validate_board_id(board_id)?;
        validate_snapshot_id(snapshot_id)?;
        let mut guard = self.boards.write().await;
        let record = self.ensure_board_record_mut(&mut guard, board_id)?;
        let before = record.document.snapshots.len();
        record.document.snapshots.retain(|s| s.id != snapshot_id);
        let removed = record.document.snapshots.len() < before;
        let _ = fs::remove_file(snapshot_payload_path(&record.board_dir, snapshot_id));
        if !removed {
            return Ok(None);
        }
        sync_loro_from_document(&record.doc, &record.document)?;
        Ok(Some(persist_args_for_record(record)))
    }
}

fn ensure_child_map(parent: &LoroMap, key: &str) -> Result<LoroMap, String> {
    if let Some(ValueOrContainer::Container(Container::Map(existing))) = parent.get(key) {
        return Ok(existing);
    }
    parent
        .insert_container(key, LoroMap::new())
        .map_err(|e| e.to_string())
}

fn write_json_diff_to_loro_map(target: &LoroMap, value: &serde_json::Value) -> Result<(), String> {
    let Some(obj) = value.as_object() else {
        return Ok(());
    };
    let existing_keys: Vec<String> = target.keys().map(|k| k.to_string()).collect();
    for key in existing_keys {
        if !obj.contains_key(&key) {
            target.delete(&key).map_err(|e| e.to_string())?;
        }
    }
    for (k, v) in obj {
        if v.is_object() {
            let existing_is_map = matches!(
                target.get(k),
                Some(ValueOrContainer::Container(Container::Map(_)))
            );
            if existing_is_map || target.get(k).is_none() {
                let child = ensure_child_map(target, k)?;
                write_json_diff_to_loro_map(&child, v)?;
                continue;
            }
        }
        let unchanged = target
            .get(k)
            .and_then(|entry| entry.as_value().cloned())
            .and_then(|lv| serde_json::to_value(lv).ok())
            .is_some_and(|existing| json_values_equal(&existing, v));
        if !unchanged {
            let loro_val: LoroValue =
                serde_json::from_value(v.clone()).map_err(|e| e.to_string())?;
            target.insert(k, loro_val).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

fn write_nodes_to_loro(doc: &LoroDoc, nodes: &[fsd_contract::ShapeNode]) -> Result<(), String> {
    let nodes_map = doc.get_map("nodes");
    let mut keep_node_ids = std::collections::HashSet::with_capacity(nodes.len());
    for node in nodes {
        keep_node_ids.insert(node.id.as_str());
        let raw = serde_json::to_value(node).map_err(|e| e.to_string())?;
        let node_map = ensure_child_map(&nodes_map, &node.id)?;
        write_json_diff_to_loro_map(&node_map, &raw)?;
    }
    let existing_node_ids: Vec<String> = nodes_map.keys().map(|k| k.to_string()).collect();
    for id in existing_node_ids {
        if !keep_node_ids.contains(id.as_str()) {
            nodes_map.delete(&id).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

fn write_non_nodes_to_loro(doc: &LoroDoc, document: &BoardDocument) -> Result<(), String> {
    let snaps_map = doc.get_map("snapshots");
    let mut keep_snap_ids = std::collections::HashSet::with_capacity(document.snapshots.len());
    for snap in &document.snapshots {
        keep_snap_ids.insert(snap.id.as_str());
        let raw = serde_json::to_value(snap).map_err(|e| e.to_string())?;
        let unchanged = snaps_map
            .get(&snap.id)
            .and_then(|entry| entry.as_value().cloned())
            .and_then(|lv| serde_json::to_value(lv).ok())
            .is_some_and(|existing| json_values_equal(&existing, &raw));
        if !unchanged {
            let loro_val: LoroValue = serde_json::from_value(raw).map_err(|e| e.to_string())?;
            snaps_map.insert(&snap.id, loro_val).map_err(|e| e.to_string())?;
        }
    }
    let existing_snap_ids: Vec<String> = snaps_map.keys().map(|k| k.to_string()).collect();
    for id in existing_snap_ids {
        if !keep_snap_ids.contains(id.as_str()) {
            snaps_map.delete(&id).map_err(|e| e.to_string())?;
        }
    }

    let meta_map = doc.get_map("meta");
    match &document.active_tab_id {
        Some(active) if !active.is_empty() => {
            let same = meta_map
                .get("activeTabId")
                .and_then(|v| v.as_value().and_then(|lv| lv.as_string()).map(|s| s.as_str().to_string()))
                .as_deref()
                == Some(active.as_str());
            if !same {
                meta_map
                    .insert("activeTabId", active.as_str())
                    .map_err(|e| e.to_string())?;
            }
        }
        _ => {
            if meta_map.get("activeTabId").is_some() {
                meta_map.delete("activeTabId").map_err(|e| e.to_string())?;
            }
        }
    }
    match &document.tabs {
        Some(tabs) => {
            let raw = serde_json::to_value(tabs).map_err(|e| e.to_string())?;
            let unchanged = meta_map
                .get("tabsMeta")
                .and_then(|entry| entry.as_value().cloned())
                .and_then(|lv| serde_json::to_value(lv).ok())
                .is_some_and(|existing| json_values_equal(&existing, &raw));
            if !unchanged {
                let loro_val: LoroValue =
                    serde_json::from_value(raw).map_err(|e| e.to_string())?;
                meta_map
                    .insert("tabsMeta", loro_val)
                    .map_err(|e| e.to_string())?;
            }
        }
        None => {
            if meta_map.get("tabsMeta").is_some() {
                meta_map.delete("tabsMeta").map_err(|e| e.to_string())?;
            }
        }
    }

    // Dọn key cũ `document.payload` sau khi đã migrate sang schema mergeable
    let legacy_map = doc.get_map("document");
    if legacy_map.get("payload").is_some() {
        legacy_map.delete("payload").map_err(|e| e.to_string())?;
    }

    Ok(())
}

fn write_delta_to_loro(doc: &LoroDoc, delta: &fsd_contract::BoardDelta) -> Result<(), String> {
    let nodes_map = doc.get_map("nodes");
    for id in &delta.removed_ids {
        if nodes_map.get(id).is_some() {
            nodes_map.delete(id).map_err(|e| e.to_string())?;
        }
    }
    for node in delta.added.iter().chain(delta.updated.iter()) {
        let raw = serde_json::to_value(node).map_err(|e| e.to_string())?;
        let node_map = ensure_child_map(&nodes_map, &node.id)?;
        write_json_diff_to_loro_map(&node_map, &raw)?;
    }
    Ok(())
}

fn sync_loro_delta_with_origin(
    doc: &LoroDoc,
    delta: &fsd_contract::BoardDelta,
    all_nodes: &[fsd_contract::ShapeNode],
    origin: &str,
) -> Result<(), String> {
    let nodes_map = doc.get_map("nodes");
    // Defensive fallback if an uninitialized LoroDoc missed prior nodes.
    if nodes_map.is_empty() && all_nodes.len() > delta.added.len() {
        write_nodes_to_loro(doc, all_nodes)?;
    } else {
        write_delta_to_loro(doc, delta)?;
    }
    doc.commit_with(CommitOptions::new().origin(origin));
    Ok(())
}

fn sync_loro_nodes_with_origin(
    doc: &LoroDoc,
    nodes: &[fsd_contract::ShapeNode],
    origin: &str,
) -> Result<(), String> {
    write_nodes_to_loro(doc, nodes)?;
    doc.commit_with(CommitOptions::new().origin(origin));
    Ok(())
}

fn sync_loro_non_nodes_with_origin(
    doc: &LoroDoc,
    document: &BoardDocument,
    origin: &str,
) -> Result<(), String> {
    write_non_nodes_to_loro(doc, document)?;
    doc.commit_with(CommitOptions::new().origin(origin));
    Ok(())
}

fn sync_loro_from_document_with_origin(
    doc: &LoroDoc,
    document: &BoardDocument,
    origin: &str,
) -> Result<(), String> {
    write_nodes_to_loro(doc, &document.nodes)?;
    write_non_nodes_to_loro(doc, document)?;
    doc.commit_with(CommitOptions::new().origin(origin));
    Ok(())
}

fn sync_loro_from_document(doc: &LoroDoc, document: &BoardDocument) -> Result<(), String> {
    sync_loro_from_document_with_origin(doc, document, ORIGIN_SYSTEM)
}

#[cfg(test)]
mod tests {
    use super::*;
    use fsd_contract::{BoardCommand, ShapeKind, ShapeNode, ShapeStyle, ShapeTransform};

    fn sample_node(id: &str, x: f64, y: f64) -> ShapeNode {
        ShapeNode {
            id: id.to_string(),
            kind: ShapeKind::Rect,
            x,
            y,
            width: 160.0,
            height: 100.0,
            rotation: 0.0,
            z_index: 0,
            style: ShapeStyle {
                fill: Some("#FFFFFF".to_string()),
                gradient_enabled: false,
                gradient_direction: None,
                gradient_color: None,
                stroke: Some("#18181B".to_string()),
                stroke_style: None,
                stroke_width: 1.0,
                border_radius: 0.0,
                shadow: false,
                shadow_direction: None,
                sketch: false,
                font_family: None,
                font_size: 14.0,
                font_bold: false,
                font_italic: false,
                text_underline: false,
                text_strikethrough: false,
                text_align: None,
                vertical_align: None,
                word_wrap: None,
                color: Some("#18181B".to_string()),
                text_bg_color: None,
                text_border_color: None,
                flip_h: false,
                flip_v: false,
                opacity: 1.0,
            },
            locked: false,
            visible: true,
            group_id: None,
            name: format!("Rect {id}"),
            text: None,
            asset_ref: None,
        }
    }

    #[test]
    fn dispatch_command_with_delta_reports_changes_and_syncs_loro() {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = std::env::temp_dir().join(format!("fsd-test-delta-{nanos}"));
        let state = AppState::new(root.clone());
        let node = sample_node("n1", 10.0, 20.0);

        let (snap, delta) = state
            .dispatch_command_with_delta(
                "1",
                BoardCommand::CreateShape { node: node.clone() },
            )
            .expect("create should succeed");
        assert_eq!(snap.nodes.len(), 1);
        assert_eq!(delta.added, vec![node.clone()]);
        assert!(delta.updated.is_empty());
        assert!(delta.removed_ids.is_empty());

        let loro_doc = state
            .boards
            .try_read()
            .expect("read lock")
            .get("1")
            .expect("board 1")
            .doc
            .clone();
        let deep = loro_doc.get_map("nodes").get_deep_value();
        let json = serde_json::to_value(deep).expect("serialize loro");
        assert!(json["n1"].is_object());
        assert_eq!(json["n1"]["x"], 10.0);

        let (_, tx_delta) = state
            .dispatch_command_with_delta(
                "1",
                BoardCommand::CommitTransform {
                    transforms: vec![ShapeTransform {
                        id: "n1".to_string(),
                        x: 50.0,
                        y: 60.0,
                        width: 200.0,
                        height: 120.0,
                        rotation: 0.0,
                        name: None,
                        text: None,
                    }],
                },
            )
            .expect("transform should succeed");
        assert!(tx_delta.added.is_empty());
        assert_eq!(tx_delta.updated.len(), 1);
        assert_eq!(tx_delta.updated[0].x, 50.0);

        let (after_del, del_delta) = state
            .dispatch_command_with_delta(
                "1",
                BoardCommand::DeleteShapes {
                    ids: vec!["n1".to_string(), "missing".to_string()],
                },
            )
            .expect("delete should succeed");
        assert!(after_del.nodes.is_empty());
        assert_eq!(del_delta.removed_ids, vec!["n1".to_string()]);
    }

    #[test]
    fn rename_board_sync_trims_suffix_and_updates_manifest() {
        let root = std::env::temp_dir().join("fsd-test-rename");
        let _ = fs::remove_dir_all(&root);
        let board_dir = root.join("boards").join("1");
        fs::create_dir_all(&board_dir).expect("create board dir");

        let state = AppState::new(root.clone());
        let initial = state.open_board_sync("1").expect("open default");
        fs::write(
            board_dir.join("manifest.json"),
            serde_json::to_string(&initial.meta).expect("serialize meta"),
        )
        .expect("write manifest");

        assert!(state.rename_board_sync("1", "   .fsd  ").is_err());

        let renamed = state
            .rename_board_sync("1", "  Checkout Flow.fsd  ")
            .expect("rename should succeed");
        assert_eq!(renamed.title, "Checkout Flow");

        let disk_raw = fs::read_to_string(board_dir.join("manifest.json")).expect("read manifest");
        let disk_meta: BoardMeta = serde_json::from_str(&disk_raw).expect("parse manifest");
        assert_eq!(disk_meta.title, "Checkout Flow");

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn rename_board_sync_rejects_special_chars_and_duplicate_titles() {
        let root = std::env::temp_dir().join("fsd-test-rename-validation");
        let _ = fs::remove_dir_all(&root);

        let state = AppState::new(root.clone());
        state.open_board_sync("b1").expect("open b1");
        state.open_board_sync("b2").expect("open b2");
        state
            .rename_board_sync("b1", "Trang chủ")
            .expect("rename b1");

        assert!(state.rename_board_sync("b2", "Bad/Name").is_err());
        assert!(state.rename_board_sync("b2", "Bad*Name?").is_err());
        assert!(state.rename_board_sync("b2", "CON").is_err());
        assert!(state.rename_board_sync("b2", "Trailing.").is_err());
        assert!(state.rename_board_sync("b2", &"a".repeat(101)).is_err());

        let dup_err = state
            .rename_board_sync("b2", "trang chủ.fsd")
            .expect_err("duplicate title must be rejected");
        assert!(dup_err.contains("đã tồn tại"), "unexpected err: {dup_err}");

        let ok = state
            .rename_board_sync("b2", "Trang đăng nhập (v2)")
            .expect("valid rename should succeed");
        assert_eq!(ok.title, "Trang đăng nhập (v2)");

        // Tên tiếng Việt nhiều byte tại vị trí len - 4 không được panic
        for utf8_title in ["Bản vẽ 1", "Tiếng", "Mẫu 1"] {
            let renamed = state
                .rename_board_sync("b2", utf8_title)
                .expect("Vietnamese UTF-8 title should succeed without panic");
            assert_eq!(renamed.title, utf8_title);
        }
        let with_upper_ext = state
            .rename_board_sync("b2", "Bản vẽ 1.FSD")
            .expect("UTF-8 title with uppercase .FSD suffix should strip cleanly");
        assert_eq!(with_upper_ext.title, "Bản vẽ 1");

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn delete_board_sync_removes_state_and_disk_and_guards_traversal() {
        let root = std::env::temp_dir().join("fsd-test-delete");
        let _ = fs::remove_dir_all(&root);
        let board_dir = root.join("boards").join("b1");
        fs::create_dir_all(&board_dir).expect("create board dir");

        let state = AppState::new(root.clone());
        let initial = state.open_board_sync("b1").expect("open default");
        fs::write(
            board_dir.join("manifest.json"),
            serde_json::to_string(&initial.meta).expect("serialize meta"),
        )
        .expect("write manifest");

        assert!(state.delete_board_sync("../escape").is_err());
        assert!(state.delete_board_sync("a/b").is_err());
        assert!(state.open_board_sync("../escape").is_err());
        assert!(state.rename_board_sync("../escape", "x").is_err());
        assert!(state
            .dispatch_command_with_delta(
                "../escape",
                BoardCommand::DeleteShapes { ids: vec![] },
            )
            .is_err());

        state.delete_board_sync("b1").expect("delete should succeed");
        assert!(!board_dir.exists());
        assert!(!state.boards.try_read().expect("read").contains_key("b1"));

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn create_shapes_adds_a_batch_in_one_delta() {
        let root = std::env::temp_dir().join(format!("fsd-test-create-batch-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let state = AppState::new(root.clone());
        let first = sample_node("b1", 0.0, 0.0);
        let second = sample_node("b2", 10.0, 10.0);
        let (snapshot, delta) = state
            .dispatch_command_with_delta(
                "1",
                BoardCommand::CreateShapes {
                    nodes: vec![first, second],
                },
            )
            .expect("batch create should succeed");

        assert_eq!(delta.added.len(), 2);
        assert!(delta.updated.is_empty());
        assert!(snapshot.nodes.iter().any(|n| n.id == "b2"));

        let (_, again) = state
            .dispatch_command_with_delta(
                "1",
                BoardCommand::CreateShapes {
                    nodes: vec![sample_node("b1", 5.0, 5.0)],
                },
            )
            .expect("same id should update");
        assert!(again.added.is_empty());
        assert_eq!(again.updated.len(), 1);

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn update_props_applies_shadow_direction_and_vertical_align() {
        let state = AppState::new(std::env::temp_dir().join("fsd-test-style-props"));
        let node = sample_node("s1", 0.0, 0.0);
        state
            .dispatch_command_with_delta("1", BoardCommand::CreateShape { node })
            .expect("create should succeed");

        let patch = fsd_contract::ShapePropsPatch {
            locked: None,
            visible: None,
            name: None,
            text: None,
            asset_ref: None,
            style: Some(fsd_contract::ShapeStylePatch {
                shadow_direction: Some(fsd_contract::ShadowDirection::TopLeft),
                vertical_align: Some(fsd_contract::VerticalAlign::Bottom),
                ..Default::default()
            }),
        };
        let (snap, delta) = state
            .dispatch_command_with_delta(
                "1",
                BoardCommand::UpdateProps {
                    id: "s1".to_string(),
                    patch,
                },
            )
            .expect("update props should succeed");
        assert_eq!(snap.nodes[0].style.shadow_direction, Some(fsd_contract::ShadowDirection::TopLeft));
        assert_eq!(snap.nodes[0].style.vertical_align, Some(fsd_contract::VerticalAlign::Bottom));
        assert_eq!(delta.updated.len(), 1);
    }

    #[test]
    fn boards_persist_across_restart_and_recover_legacy_loro() {
        let root = std::env::temp_dir().join("fsd-test-persist-restart");
        let _ = fs::remove_dir_all(&root);

        {
            let state = AppState::new(root.clone());
            let created = state.open_board_sync("my-board").expect("open creates on disk");
            assert_eq!(created.meta.id, "my-board");
            state
                .rename_board_sync("my-board", "Ke hoach Q1")
                .expect("rename persists manifest");
            let node = sample_node("n1", 10.0, 20.0);
            let (snap, _) = state
                .dispatch_command_with_delta("my-board", BoardCommand::CreateShape { node })
                .expect("create shape");
            let record = state
                .boards
                .try_read()
                .expect("read lock")
                .get("my-board")
                .expect("record exists")
                .clone();
            persist_board_files(&record.board_dir, &record.meta, &record.document)
                .expect("persist board files");
            assert_eq!(snap.nodes.len(), 1);

            // Simulate legacy board containing only document.loro (no manifest/document.json)
            let legacy_dir = root.join("boards").join("legacy-1");
            fs::create_dir_all(&legacy_dir).expect("create legacy dir");
            let legacy_doc = LoroDoc::new();
            sync_loro_from_document(&legacy_doc, &record.document).expect("sync legacy loro");
            let snapshot_bytes = legacy_doc
                .export(loro::ExportMode::Snapshot)
                .expect("export loro snapshot");
            fs::write(legacy_dir.join("document.loro"), snapshot_bytes)
                .expect("write legacy loro");
        }

        let restarted = AppState::new(root.clone());
        let listed = restarted.list_boards_sync().expect("list after restart");
        let saved = listed
            .iter()
            .find(|m| m.id == "my-board")
            .expect("my-board should persist");
        assert_eq!(saved.title, "Ke hoach Q1");
        assert!(listed.iter().any(|m| m.id == "legacy-1"));

        let reopened = restarted.open_board_sync("my-board").expect("reopen my-board");
        assert_eq!(reopened.meta.title, "Ke hoach Q1");
        assert_eq!(reopened.nodes.len(), 1);
        assert_eq!(reopened.nodes[0].id, "n1");

        let legacy = restarted.open_board_sync("legacy-1").expect("reopen legacy-1");
        assert_eq!(legacy.nodes.len(), 1);
        assert_eq!(legacy.nodes[0].id, "n1");

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn fsd_dialog_helpers_and_error_serialization() {
        assert_eq!(sanitize_default_fsd_filename("My Board"), "My Board.fsd");
        assert_eq!(sanitize_default_fsd_filename("My Board.fsd"), "My Board.fsd");
        assert_eq!(sanitize_default_fsd_filename("a/b:c*d"), "a-b-c-d.fsd");
        assert_eq!(sanitize_default_fsd_filename("   .fsd  "), "Untitled.fsd");

        assert_eq!(
            ensure_fsd_extension(PathBuf::from("/tmp/design")),
            PathBuf::from("/tmp/design.fsd")
        );
        assert_eq!(
            ensure_fsd_extension(PathBuf::from("/tmp/design.FSD")),
            PathBuf::from("/tmp/design.FSD")
        );
        assert_eq!(
            ensure_fsd_extension(PathBuf::from("/tmp/v1.2")),
            PathBuf::from("/tmp/v1.2.fsd")
        );

        let export_json = serde_json::to_value(ExportFsdError::Contract {
            message: "INVALID_FSD_MANIFEST".to_string(),
        })
        .expect("serialize ExportFsdError::Contract");
        assert_eq!(export_json["kind"], "contract");
        assert_eq!(export_json["message"], "INVALID_FSD_MANIFEST");

        let open_json = serde_json::to_value(OpenFsdError::Contract {
            message: "UNSUPPORTED_SCHEMA_VERSION".to_string(),
        })
        .expect("serialize OpenFsdError::Contract");
        assert_eq!(open_json["kind"], "contract");
        assert_eq!(open_json["message"], "UNSUPPORTED_SCHEMA_VERSION");
    }

    #[test]
    fn linked_fsd_path_persists_and_delete_preserves_external_file() {
        let root = std::env::temp_dir().join("fsd-test-linked-paths");
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).expect("create temp root");
        let external_file = root.join("external-design.fsd");
        fs::write(&external_file, b"keep-me").expect("write external .fsd");

        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("build tokio runtime");

        rt.block_on(async {
            let state = AppState::new(root.clone());
            assert!(state.get_linked_fsd_path("../escape").await.is_err());
            assert_eq!(
                state
                    .get_linked_fsd_path("linked-1")
                    .await
                    .expect("get initially none"),
                None
            );

            state
                .set_linked_fsd_path("linked-1", external_file.clone())
                .await
                .expect("set linked path");

            let g1 = state.next_sync_generation("linked-1");
            let g2 = state.next_sync_generation("linked-1");
            assert!(g2 > g1);

            let restarted = AppState::new(root.clone());
            assert_eq!(
                restarted
                    .get_linked_fsd_path("linked-1")
                    .await
                    .expect("reload linked path"),
                Some(external_file.clone())
            );

            restarted
                .delete_board_sync("linked-1")
                .expect("delete linked board");
            assert_eq!(
                restarted
                    .get_linked_fsd_path("linked-1")
                    .await
                    .expect("link removed"),
                None
            );
            assert!(external_file.is_file(), "external .fsd must not be deleted");

            let reloaded_after_delete = AppState::new(root.clone());
            assert_eq!(
                reloaded_after_delete
                    .get_linked_fsd_path("linked-1")
                    .await
                    .expect("link stays removed on restart"),
                None
            );
        });

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn timestamps_use_real_utc_resolve_legacy_and_update_on_mutation() {
        assert_eq!(format_system_time_iso_utc(UNIX_EPOCH), "1970-01-01T00:00:00Z");
        assert_eq!(
            format_system_time_iso_utc(UNIX_EPOCH + std::time::Duration::from_secs(1_709_164_800)),
            "2024-02-29T00:00:00Z"
        );
        assert_eq!(
            format_system_time_iso_utc(UNIX_EPOCH + std::time::Duration::from_secs(1_798_070_400)),
            LEGACY_PLACEHOLDER_TIMESTAMP
        );

        let root = std::env::temp_dir().join("fsd-test-timestamps");
        let _ = fs::remove_dir_all(&root);
        let board_dir = root.join("boards").join("legacy-ts");
        fs::create_dir_all(&board_dir).expect("create board dir");

        let default_rec = build_default_board_record(&root, "fresh");
        assert_ne!(default_rec.meta.created_at, LEGACY_PLACEHOLDER_TIMESTAMP);
        assert_ne!(default_rec.meta.updated_at, LEGACY_PLACEHOLDER_TIMESTAMP);
        assert!(default_rec.meta.updated_at.ends_with('Z'));

        let mut legacy_meta = BoardMeta {
            id: "legacy-ts".to_string(),
            title: "Legacy".to_string(),
            schema_version: CURRENT_SCHEMA_VERSION,
            app_version: env!("CARGO_PKG_VERSION").to_string(),
            created_at: LEGACY_PLACEHOLDER_TIMESTAMP.to_string(),
            updated_at: LEGACY_PLACEHOLDER_TIMESTAMP.to_string(),
        };
        fs::write(
            board_dir.join("manifest.json"),
            serde_json::to_string(&legacy_meta).expect("serialize legacy meta"),
        )
        .expect("write manifest");

        resolve_legacy_meta_timestamps(&board_dir, &mut legacy_meta);
        assert_ne!(legacy_meta.created_at, LEGACY_PLACEHOLDER_TIMESTAMP);
        assert_ne!(legacy_meta.updated_at, LEGACY_PLACEHOLDER_TIMESTAMP);

        let mut custom_meta = legacy_meta.clone();
        custom_meta.created_at = "2026-01-02T03:04:05Z".to_string();
        custom_meta.updated_at = "2026-02-03T04:05:06Z".to_string();
        resolve_legacy_meta_timestamps(&board_dir, &mut custom_meta);
        assert_eq!(custom_meta.created_at, "2026-01-02T03:04:05Z");
        assert_eq!(custom_meta.updated_at, "2026-02-03T04:05:06Z");

        // Verify rename and dispatch update snapshot/meta updated_at from an old timestamp.
        let state = AppState::new(root.clone());
        let old_ts = "2026-01-01T00:00:00Z".to_string();
        {
            let mut guard = state.boards.try_write().expect("write lock");
            let mut rec = build_default_board_record(&root, "mut-ts");
            rec.meta.created_at = old_ts.clone();
            rec.meta.updated_at = old_ts.clone();
            guard.insert("mut-ts".to_string(), rec);
        }

        let (snap, _) = state
            .dispatch_command_with_delta(
                "mut-ts",
                BoardCommand::CreateShape {
                    node: sample_node("t1", 0.0, 0.0),
                },
            )
            .expect("dispatch create shape");
        assert_ne!(snap.meta.updated_at, old_ts);

        {
            let mut guard = state.boards.try_write().expect("write lock");
            let rec = guard.get_mut("mut-ts").expect("record exists");
            rec.meta.updated_at = old_ts.clone();
        }
        let renamed = state
            .rename_board_sync("mut-ts", "Renamed Board")
            .expect("rename");
        assert_ne!(renamed.updated_at, old_ts);

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn finder_rename_and_in_app_rename_keep_linked_fsd_in_sync() {
        let root = std::env::temp_dir().join("fsd-test-finder-rename");
        let _ = fs::remove_dir_all(&root);
        let docs_dir = root.join("docs");
        fs::create_dir_all(&docs_dir).expect("create docs dir");

        let original_file = docs_dir.join("BanDau.fsd");
        fs::write(&original_file, b"payload").expect("write original file");
        let other_file = docs_dir.join("TrungTen.fsd");
        fs::write(&other_file, b"other").expect("write conflicting file");

        // Backward-compat: legacy plain-string linked-fsd-paths.json
        let legacy_json = serde_json::json!({
            "b-sync": original_file.to_string_lossy()
        });
        fs::write(
            root.join(LINKED_PATHS_FILE),
            serde_json::to_string(&legacy_json).expect("serialize legacy map"),
        )
        .expect("write legacy linked paths");

        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("build tokio runtime");

        rt.block_on(async {
            let state = AppState::new(root.clone());
            let _ = state.open_board_sync("b-sync").expect("seed board");
            state
                .rename_board_sync("b-sync", "BanDau")
                .expect("initial title");

            assert_eq!(
                state.get_linked_fsd_path("b-sync").await.expect("get path"),
                Some(original_file.clone())
            );

            // Simulate Finder rename in the same directory
            #[cfg(unix)]
            {
                let finder_renamed = docs_dir.join("SauKhiDoiTen.fsd");
                fs::rename(&original_file, &finder_renamed).expect("simulate finder rename");

                let reconciled = state
                    .reconcile_linked_fsd_path("b-sync")
                    .await
                    .expect("should detect finder rename");
                assert_eq!(reconciled.0, finder_renamed);
                assert_eq!(reconciled.1.as_deref(), Some("SauKhiDoiTen"));

                let snap = state.open_board_async("b-sync").await.expect("reopen board");
                assert_eq!(snap.meta.title, "SauKhiDoiTen");
                assert_eq!(
                    state.get_linked_fsd_path("b-sync").await.expect("linked path"),
                    Some(finder_renamed.clone())
                );

                // In-app rename should reject overwriting a different file
                assert!(state
                    .rename_board_and_linked_file("b-sync", "TrungTen")
                    .await
                    .is_err());

                // In-app rename should rename the linked file on disk cleanly
                let (renamed_meta, active_path) = state
                    .rename_board_and_linked_file("b-sync", "TenMoiTrongApp")
                    .await
                    .expect("in-app rename should succeed");
                let expected = docs_dir.join("TenMoiTrongApp.fsd");
                assert_eq!(renamed_meta.title, "TenMoiTrongApp");
                assert_eq!(active_path, Some(expected.clone()));
                assert!(expected.is_file());
                assert!(!finder_renamed.exists());
            }
        });

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn is_same_target_file_blocks_unrelated_collision_when_identity_is_none() {
        let dir = PathBuf::from("/tmp/example");
        let old_path = dir.join("BoardA.fsd");
        let other_path = dir.join("BoardB.fsd");
        let case_only_path = dir.join("boarda.fsd");

        // Windows / unknown identity: must NOT treat different filenames as same file
        assert!(!is_same_target_file(&old_path, &other_path, None, None));
        // Case-only rename in same directory is allowed when identity is unavailable
        assert!(is_same_target_file(&old_path, &case_only_path, None, None));
        // Unix identities: matching dev/ino is same file, mismatching is collision
        let id_a = Some(FileIdentity { dev: 1, ino: 100 });
        let id_b = Some(FileIdentity { dev: 1, ino: 200 });
        assert!(is_same_target_file(&old_path, &case_only_path, id_a, id_a));
        assert!(!is_same_target_file(&old_path, &other_path, id_a, id_b));
    }

    #[test]
    fn concurrent_write_file_atomic_never_races_or_corrupts() {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("fsd-atomic-race-{nanos}"));
        fs::create_dir_all(&dir).unwrap();
        let target = std::sync::Arc::new(dir.join("manifest.json"));

        let mut handles = Vec::new();
        for t in 0..12 {
            let p = target.clone();
            handles.push(std::thread::spawn(move || {
                for i in 0..30 {
                    let payload = format!("{{\"thread\":{t},\"iter\":{i}}}");
                    write_file_atomic(&p, &payload).expect("write_file_atomic must not race");
                    let raw = fs::read_to_string(&*p).expect("target must exist");
                    let _: serde_json::Value =
                        serde_json::from_str(&raw).expect("target JSON must stay valid");
                }
            }));
        }
        for h in handles {
            h.join().unwrap();
        }
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn list_boards_sync_skips_corrupt_manifest_and_records_warning() {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = std::env::temp_dir().join(format!("fsd-manifest-corrupt-{nanos}"));
        let good_dir = root.join("boards").join("good-board");
        let bad_dir = root.join("boards").join("bad-board");
        fs::create_dir_all(&good_dir).unwrap();
        fs::create_dir_all(&bad_dir).unwrap();

        let good_meta = BoardMeta {
            id: "good-board".to_string(),
            title: "Good".to_string(),
            schema_version: CURRENT_SCHEMA_VERSION,
            app_version: "0.1.0".to_string(),
            created_at: "2026-01-01T00:00:00Z".to_string(),
            updated_at: "2026-01-01T00:00:00Z".to_string(),
        };
        persist_manifest(&good_dir, &good_meta).unwrap();
        fs::write(bad_dir.join("manifest.json"), "{not-valid-json").unwrap();

        let state = AppState::new(root.clone());
        let listed = state.list_boards_sync().expect("list must not crash");
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].id, "good-board");
        let warnings = state.get_storage_warnings();
        assert_eq!(warnings.len(), 1);
        assert_eq!(warnings[0].board_id, "bad-board");
        assert_eq!(warnings[0].kind, StorageWarningKind::ManifestCorrupt);

        assert!(state.dismiss_storage_warning("bad-board", StorageWarningKind::ManifestCorrupt));
        assert!(state.get_storage_warnings().is_empty());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn load_board_preserves_loro_oplog_across_reload() {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = std::env::temp_dir().join(format!("fsd-oplog-reload-{nanos}"));
        let board_dir = root.join("boards").join("b1");
        let meta = BoardMeta {
            id: "b1".to_string(),
            title: "History".to_string(),
            schema_version: CURRENT_SCHEMA_VERSION,
            app_version: "0.1.0".to_string(),
            created_at: "2026-01-01T00:00:00Z".to_string(),
            updated_at: "2026-01-01T00:00:00Z".to_string(),
        };
        let document = BoardDocument {
            nodes: vec![sample_node("n1", 42.0, 24.0)],
            snapshots: Vec::new(),
            tabs: None,
            active_tab_id: None,
        };
        persist_board_files(&board_dir, &meta, &document).unwrap();
        let doc = LoroDoc::new();
        sync_loro_from_document(&doc, &document).unwrap();
        let saved_vv = doc.oplog_vv();
        save_doc_to_disk_sync(&doc, &board_dir.join("document.loro")).unwrap();

        let (loaded, _warnings) =
            load_board_record_from_disk(&root, "b1").expect("load must succeed");
        let record = loaded.expect("record must exist");
        assert_eq!(record.doc.oplog_vv(), saved_vv);
        assert_eq!(record.document.nodes.len(), 1);
        assert_eq!(record.document.nodes[0].x, 42.0);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn load_board_migrates_legacy_document_payload() {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = std::env::temp_dir().join(format!("fsd-legacy-migrate-{nanos}"));
        let board_dir = root.join("boards").join("legacy1");
        fs::create_dir_all(&board_dir).unwrap();
        let meta = BoardMeta {
            id: "legacy1".to_string(),
            title: "Legacy".to_string(),
            schema_version: CURRENT_SCHEMA_VERSION,
            app_version: "0.1.0".to_string(),
            created_at: "2026-01-01T00:00:00Z".to_string(),
            updated_at: "2026-01-01T00:00:00Z".to_string(),
        };
        persist_manifest(&board_dir, &meta).unwrap();

        let document = BoardDocument {
            nodes: vec![sample_node("legacy-node", 10.0, 20.0)],
            snapshots: Vec::new(),
            tabs: None,
            active_tab_id: None,
        };
        let legacy_doc = LoroDoc::new();
        let raw = serde_json::to_value(&document).unwrap();
        let lv: LoroValue = serde_json::from_value(raw).unwrap();
        legacy_doc.get_map("document").insert("payload", lv).unwrap();
        legacy_doc.commit();
        save_doc_to_disk_sync(&legacy_doc, &board_dir.join("document.loro")).unwrap();

        let (loaded, _warnings) =
            load_board_record_from_disk(&root, "legacy1").expect("migrate must succeed");
        let record = loaded.expect("record must exist");
        assert_eq!(record.document.nodes[0].id, "legacy-node");
        assert!(!record.doc.get_map("nodes").is_empty());
        assert!(record.doc.get_map("document").get("payload").is_none());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn load_board_recovers_from_bak_when_primary_corrupt() {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = std::env::temp_dir().join(format!("fsd-bak-recover-{nanos}"));
        let board_dir = root.join("boards").join("rec1");
        fs::create_dir_all(&board_dir).unwrap();
        let meta = BoardMeta {
            id: "rec1".to_string(),
            title: "Recovered".to_string(),
            schema_version: CURRENT_SCHEMA_VERSION,
            app_version: "0.1.0".to_string(),
            created_at: "2026-01-01T00:00:00Z".to_string(),
            updated_at: "2026-01-01T00:00:00Z".to_string(),
        };
        persist_manifest(&board_dir, &meta).unwrap();

        let document = BoardDocument {
            nodes: vec![sample_node("bak-node", 7.0, 8.0)],
            snapshots: Vec::new(),
            tabs: None,
            active_tab_id: None,
        };
        let doc = LoroDoc::new();
        sync_loro_from_document(&doc, &document).unwrap();
        let loro_path = board_dir.join("document.loro");
        save_doc_to_disk_sync(&doc, &loro_path).unwrap();
        // Ghi bản hợp lệ vào .bak và phá file chính
        fs::copy(&loro_path, fsd_core::utils::backup_path_for(&loro_path)).unwrap();
        fs::write(&loro_path, b"CORRUPT_BYTES").unwrap();

        let (loaded, warnings) =
            load_board_record_from_disk(&root, "rec1").expect("must recover from .bak");
        let record = loaded.expect("record must exist");
        assert_eq!(record.document.nodes[0].id, "bak-node");
        assert!(warnings
            .iter()
            .any(|w| w.kind == StorageWarningKind::RecoveredFromBackup));
        assert!(warnings
            .iter()
            .any(|w| w.kind == StorageWarningKind::CorruptQuarantined));
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn load_board_blocks_when_all_files_corrupt() {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = std::env::temp_dir().join(format!("fsd-all-corrupt-{nanos}"));
        let board_dir = root.join("boards").join("dead1");
        fs::create_dir_all(&board_dir).unwrap();
        let meta = BoardMeta {
            id: "dead1".to_string(),
            title: "Dead".to_string(),
            schema_version: CURRENT_SCHEMA_VERSION,
            app_version: "0.1.0".to_string(),
            created_at: "2026-01-01T00:00:00Z".to_string(),
            updated_at: "2026-01-01T00:00:00Z".to_string(),
        };
        persist_manifest(&board_dir, &meta).unwrap();
        let loro_path = board_dir.join("document.loro");
        fs::write(&loro_path, b"GARBAGE_PRIMARY").unwrap();
        fs::write(fsd_core::utils::backup_path_for(&loro_path), b"GARBAGE_BAK").unwrap();
        fs::write(board_dir.join("document.json"), "{broken-json").unwrap();

        let res = load_board_record_from_disk(&root, "dead1");
        assert!(res.is_err(), "all-corrupt board must return Err instead of blank board");
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn board_asset_round_trip_rejects_bad_input() {
        let root = std::env::temp_dir().join(format!("fsd-asset-{}", std::process::id()));
        let state = AppState::new(root.clone());
        let asset_ref = state.add_board_asset("board-1", "png", b"abc").expect("add");
        assert!(asset_ref.starts_with("assets/") && asset_ref.ends_with(".png"));
        assert_eq!(state.read_board_asset("board-1", &asset_ref).expect("read"), b"abc");
        assert!(state.add_board_asset("board-1", "exe", b"abc").is_err());
        assert!(state.add_board_asset("../x", "png", b"abc").is_err());
        assert!(state.read_board_asset("board-1", "assets/../manifest.json").is_err());
        assert!(state.read_board_asset("board-1", "manifest.json").is_err());
        assert!(state.validate_board_asset_ref("../evil", &asset_ref).is_err());
        assert!(state.validate_board_asset_ref("board-1", &"a".repeat(64)).is_err());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn validate_board_id_rejects_traversal_and_nul() {
        assert!(validate_board_id("../secret").is_err());
        assert!(validate_board_id("foo/bar").is_err());
        assert!(validate_board_id("foo\\bar").is_err());
        assert!(validate_board_id("foo\0bar").is_err());
        assert!(validate_board_id("   ").is_err());
        assert!(validate_board_id("valid-board_1").is_ok());
    }

    #[test]
    fn snapshot_validation_enforces_id_and_60_char_label_limit() {
        assert!(validate_snapshot_id("../evil").is_err());
        assert!(validate_snapshot_id("snap/1").is_err());
        assert!(validate_snapshot_id("").is_err());
        assert!(validate_snapshot_id("snap-123_abc").is_ok());

        let exact_60: String = "ă".repeat(60);
        let over_60: String = "ă".repeat(61);
        assert_eq!(normalize_snapshot_label(Some(exact_60.clone())).unwrap(), Some(exact_60));
        assert_eq!(
            normalize_snapshot_label(Some(over_60)).unwrap_err(),
            SNAPSHOT_LABEL_TOO_LONG_MSG
        );
        assert_eq!(normalize_snapshot_label(Some("   ".to_string())).unwrap(), None);
    }

    #[tokio::test]
    async fn snapshot_lifecycle_create_dedup_restore_and_delete() {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = std::env::temp_dir().join(format!("fsd-snap-test-{nanos}"));
        let state = AppState::new(root.clone());
        let board_id = "board-snap";

        let node_v1 = fsd_contract::ShapeNode {
            id: "n1".to_string(),
            kind: fsd_contract::ShapeKind::Rect,
            x: 10.0,
            y: 20.0,
            width: 100.0,
            height: 60.0,
            rotation: 0.0,
            z_index: 0,
            style: fsd_contract::ShapeStyle {
                fill: Some("#111111".to_string()),
                gradient_enabled: false,
                gradient_direction: None,
                gradient_color: None,
                stroke: None,
                stroke_style: None,
                stroke_width: 1.0,
                border_radius: 4.0,
                shadow: false,
                shadow_direction: None,
                sketch: false,
                font_family: None,
                font_size: 14.0,
                font_bold: false,
                font_italic: false,
                text_underline: false,
                text_strikethrough: false,
                text_align: None,
                vertical_align: None,
                word_wrap: None,
                color: None,
                text_bg_color: None,
                text_border_color: None,
                flip_h: false,
                flip_v: false,
                opacity: 1.0,
            },
            locked: false,
            visible: true,
            group_id: None,
            name: "Rect 1".to_string(),
            text: Some("v1".to_string()),
            asset_ref: None,
        };

        state
            .dispatch_command_with_delta_async(
                board_id,
                fsd_contract::BoardCommand::CreateShape { node: node_v1.clone() },
            )
            .await
            .unwrap();

        let (snap_v1, room_snap_v1, pruned_v1, _) = state
            .create_snapshot_async(board_id, Some("Mốc 1".to_string()), false)
            .await
            .unwrap();
        let snap_v1 = snap_v1.expect("manual snapshot created");
        assert!(room_snap_v1.is_some());
        assert!(pruned_v1.is_empty());
        assert_eq!(snap_v1.node_count, 1);
        assert!(snap_v1.has_payload);
        assert!(!snap_v1.is_auto);

        // Auto-snapshot with identical state should be skipped (dedup)
        let (dup_auto, _, _, _) = state
            .create_snapshot_async(board_id, None, true)
            .await
            .unwrap();
        assert!(dup_auto.is_none());

        // Mutate node, then restore snap_v1
        let mut node_v2 = node_v1.clone();
        node_v2.text = Some("v2".to_string());
        state
            .dispatch_command_with_delta_async(
                board_id,
                fsd_contract::BoardCommand::CreateShape { node: node_v2 },
            )
            .await
            .unwrap();

        let (restored, delta, backup_room_record, _) = state
            .restore_snapshot_async(board_id, &snap_v1.id)
            .await
            .unwrap();
        assert_eq!(restored.nodes[0].text.as_deref(), Some("v1"));
        assert_eq!(delta.updated.len(), 1);
        assert!(backup_room_record.is_some());

        let listed = state.list_snapshots_async(board_id).await.unwrap();
        assert_eq!(listed.len(), 2, "must include safety checkpoint before restore");
        assert!(listed.iter().any(|s| s.label.as_deref() == Some("Trước khi khôi phục")));

        // Verify full snapshot export -> remote peer reconciliation + remote restore
        let peer_root = std::env::temp_dir().join(format!(
            "fsd-snapshot-peer-test-{}",
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        let peer_state = AppState::new(peer_root.clone());
        let exported = state.export_room_snapshot_records_async(board_id, None).await;
        assert_eq!(exported.len(), 2);
        let synced = peer_state
            .apply_remote_snapshots_async(board_id, exported.clone())
            .await
            .unwrap()
            .expect("peer should receive 2 remote snapshots");
        assert_eq!(synced.len(), 2);
        assert!(synced.iter().all(|s| s.has_payload && s.node_count == 1));
        // Second identical sync is a no-op
        let synced_again = peer_state
            .apply_remote_snapshots_async(board_id, exported)
            .await
            .unwrap();
        assert!(synced_again.is_none());

        // Delete removes both metadata entry and payload file, and remote empty sync removes on peer
        state
            .delete_snapshot_async(board_id, &snap_v1.id)
            .await
            .unwrap();
        let after_del = state.list_snapshots_async(board_id).await.unwrap();
        assert!(!after_del.iter().any(|s| s.id == snap_v1.id));

        let remaining_exported = state.export_room_snapshot_records_async(board_id, None).await;
        let peer_after_del = peer_state
            .apply_remote_snapshots_async(board_id, remaining_exported)
            .await
            .unwrap()
            .expect("peer should prune deleted snapshot");
        assert_eq!(peer_after_del.len(), 1);
        assert!(!peer_after_del.iter().any(|s| s.id == snap_v1.id));

        let _ = fs::remove_dir_all(&peer_root);
        let _ = fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn one_undo_reverts_name_and_text_committed_with_a_transform() {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = std::env::temp_dir().join(format!("fsd-undo-name-test-{nanos}"));
        let state = AppState::new(root.clone());
        let board_id = "board-undo-name";
        let node = sample_node("n1", 10.0, 20.0);
        state
            .dispatch_command_with_delta_async(
                board_id,
                BoardCommand::CreateShape { node: node.clone() },
            )
            .await
            .unwrap();
        state
            .dispatch_command_with_delta_async(
                board_id,
                BoardCommand::CommitTransform {
                    transforms: vec![ShapeTransform {
                        id: "n1".to_string(),
                        x: node.x,
                        y: node.y,
                        width: node.width,
                        height: node.height,
                        rotation: node.rotation,
                        name: Some("Renamed".to_string()),
                        text: Some("new text".to_string()),
                    }],
                },
            )
            .await
            .unwrap();
        let changed = state.open_board_async(board_id).await.unwrap();
        assert_eq!(changed.nodes[0].name, "Renamed");

        state.undo_board_async(board_id).await.unwrap();
        let undone = state.open_board_async(board_id).await.unwrap();
        assert_eq!(undone.nodes[0].name, node.name);
        assert_eq!(undone.nodes[0].text, node.text);
        let _ = std::fs::remove_dir_all(root);
    }

    #[tokio::test]
    async fn undo_redo_tracks_local_ops_excludes_remote_and_emits_delta() {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = std::env::temp_dir().join(format!("fsd-undo-redo-test-{nanos}"));
        let state = AppState::new(root.clone());
        let board_id = "board-undo";

        // Initial state has nothing to undo/redo.
        let init = state.get_undo_redo_state_async(board_id).await.unwrap();
        assert_eq!(
            init,
            UndoRedoState {
                can_undo: false,
                can_redo: false
            }
        );

        // 1. Add shape n1
        let n1 = sample_node("n1", 10.0, 20.0);
        state
            .dispatch_command_with_delta_async(board_id, BoardCommand::CreateShape { node: n1.clone() })
            .await
            .unwrap();
        let st1 = state.get_undo_redo_state_async(board_id).await.unwrap();
        assert!(st1.can_undo && !st1.can_redo);

        // 2. Move n1 -> (120, 240)
        state
            .dispatch_command_with_delta_async(
                board_id,
                BoardCommand::CommitTransform {
                    transforms: vec![ShapeTransform {
                        id: "n1".to_string(),
                        x: 120.0,
                        y: 240.0,
                        width: 160.0,
                        height: 100.0,
                        rotation: 0.0,
                        name: None,
                        text: None,
                    }],
                },
            )
            .await
            .unwrap();

        // 3. Apply a remote peer shape n_remote -> MUST NOT be undone by local Undo!
        state.mark_board_dirty_offline(board_id, false).await;
        let n_remote = sample_node("n_remote", 400.0, 400.0);
        let mut remote_doc = state.open_board_async(board_id).await.unwrap();
        remote_doc.nodes.push(n_remote.clone());
        let remote_delta = state
            .apply_remote_document(
                board_id,
                BoardDocument {
                    nodes: remote_doc.nodes,
                    snapshots: Vec::new(),
                    tabs: None,
                    active_tab_id: None,
                },
            )
            .await
            .unwrap();
        assert!(remote_delta.is_some());

        // 4. Delete local shape n1
        state
            .dispatch_command_with_delta_async(
                board_id,
                BoardCommand::DeleteShapes {
                    ids: vec!["n1".to_string()],
                },
            )
            .await
            .unwrap();
        let after_delete = state.open_board_async(board_id).await.unwrap();
        assert_eq!(after_delete.nodes.len(), 1);
        assert_eq!(after_delete.nodes[0].id, "n_remote");

        // Undo #1 -> restores deleted n1 at (120, 240); n_remote stays intact
        let (res_u1, delta_u1, _) = state.undo_board_async(board_id).await.unwrap();
        assert!(res_u1.applied);
        assert!(res_u1.can_undo && res_u1.can_redo);
        assert_eq!(delta_u1.added.len(), 1);
        assert_eq!(delta_u1.added[0].id, "n1");
        assert_eq!(delta_u1.added[0].x, 120.0);
        assert!(res_u1.snapshot.nodes.iter().any(|n| n.id == "n_remote"));

        // Undo #2 -> reverts move back to (10, 20); n_remote stays intact
        let (res_u2, delta_u2, _) = state.undo_board_async(board_id).await.unwrap();
        assert!(res_u2.applied);
        assert_eq!(delta_u2.updated.len(), 1);
        assert_eq!(delta_u2.updated[0].x, 10.0);
        assert_eq!(delta_u2.updated[0].y, 20.0);
        assert!(res_u2.snapshot.nodes.iter().any(|n| n.id == "n_remote"));

        // Undo #3 -> removes local n1; n_remote is STILL preserved (remote origin excluded!)
        let (res_u3, delta_u3, _) = state.undo_board_async(board_id).await.unwrap();
        assert!(res_u3.applied);
        assert!(!res_u3.can_undo && res_u3.can_redo);
        assert_eq!(delta_u3.removed_ids, vec!["n1".to_string()]);
        assert_eq!(res_u3.snapshot.nodes.len(), 1);
        assert_eq!(res_u3.snapshot.nodes[0].id, "n_remote");

        // Redo #1 -> re-adds n1 at (10, 20)
        let (res_r1, delta_r1, _) = state.redo_board_async(board_id).await.unwrap();
        assert!(res_r1.applied);
        assert_eq!(delta_r1.added.len(), 1);
        assert_eq!(delta_r1.added[0].x, 10.0);

        // Redo #2 -> moves n1 back to (120, 240)
        let (res_r2, delta_r2, _) = state.redo_board_async(board_id).await.unwrap();
        assert!(res_r2.applied);
        assert_eq!(delta_r2.updated.len(), 1);
        assert_eq!(delta_r2.updated[0].x, 120.0);

        // Redo #3 -> deletes n1 again; redo stack now empty
        let (res_r3, delta_r3, _) = state.redo_board_async(board_id).await.unwrap();
        assert!(res_r3.applied);
        assert!(res_r3.can_undo && !res_r3.can_redo);
        assert_eq!(delta_r3.removed_ids, vec!["n1".to_string()]);

        let _ = fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn undo_after_restore_snapshot_reverts_nodes_without_dropping_backup_snapshot() {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = std::env::temp_dir().join(format!("fsd-undo-restore-test-{nanos}"));
        let state = AppState::new(root.clone());
        let board_id = "board-undo-restore";

        let n1 = sample_node("n1", 10.0, 10.0);
        state
            .dispatch_command_with_delta_async(board_id, BoardCommand::CreateShape { node: n1 })
            .await
            .unwrap();
        let (snap_v1, _, _, _) = state
            .create_snapshot_async(board_id, Some("Mốc v1".to_string()), false)
            .await
            .unwrap();
        let snap_v1 = snap_v1.unwrap();

        // Move n1 to x=300
        state
            .dispatch_command_with_delta_async(
                board_id,
                BoardCommand::CommitTransform {
                    transforms: vec![ShapeTransform {
                        id: "n1".to_string(),
                        x: 300.0,
                        y: 10.0,
                        width: 160.0,
                        height: 100.0,
                        rotation: 0.0,
                        name: None,
                        text: None,
                    }],
                },
            )
            .await
            .unwrap();

        // Restore v1 -> n1 back to x=10, plus safety backup snapshot added
        let (restored, _, _, _) = state
            .restore_snapshot_async(board_id, &snap_v1.id)
            .await
            .unwrap();
        assert_eq!(restored.nodes[0].x, 10.0);
        assert_eq!(restored.snapshots.len(), 2);

        // Undo immediately -> reverts restore back to x=300 while keeping both snapshot entries intact
        let (undone, _, _) = state.undo_board_async(board_id).await.unwrap();
        assert!(undone.applied);
        assert_eq!(undone.snapshot.nodes[0].x, 300.0);
        assert_eq!(undone.snapshot.snapshots.len(), 2);

        let _ = fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn shallow_snapshot_compacts_large_oplog_on_reload_without_data_loss() {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = std::env::temp_dir().join(format!("fsd-shallow-compact-test-{nanos}"));
        let board_id = "board-shallow";

        {
            let state = AppState::new(root.clone());
            let n1 = sample_node("n1", 0.0, 0.0);
            state
                .dispatch_command_with_delta_async(board_id, BoardCommand::CreateShape { node: n1 })
                .await
                .unwrap();

            // Perform > SHALLOW_SNAPSHOT_OP_THRESHOLD updates in-session.
            // In-session undo stack MUST remain available (compaction never happens mid-session).
            for step in 1..=(SHALLOW_SNAPSHOT_OP_THRESHOLD + 40) {
                state
                    .dispatch_command_with_delta_async(
                        board_id,
                        BoardCommand::CommitTransform {
                            transforms: vec![ShapeTransform {
                                id: "n1".to_string(),
                                x: step as f64,
                                y: 20.0,
                                width: 160.0,
                                height: 100.0,
                                rotation: 0.0,
                                name: None,
                                text: None,
                            }],
                        },
                    )
                    .await
                    .unwrap();
            }

            let in_session = state.get_undo_redo_state_async(board_id).await.unwrap();
            assert!(
                in_session.can_undo,
                "mid-session edits must keep undo stack intact"
            );
            state.flush_all_sync();
        }

        let loro_path = root.join("boards").join(board_id).join("document.loro");
        let size_before = fs::metadata(&loro_path).unwrap().len();

        // Reload board in a fresh AppState -> triggers shallow snapshot compaction on disk.
        let reloaded_state = AppState::new(root.clone());
        let snapshot = reloaded_state.open_board_async(board_id).await.unwrap();
        assert_eq!(snapshot.nodes.len(), 1);
        assert_eq!(snapshot.nodes[0].id, "n1");
        assert_eq!(
            snapshot.nodes[0].x,
            (SHALLOW_SNAPSHOT_OP_THRESHOLD + 40) as f64
        );

        let (is_shallow, ops_after) = {
            let guard = reloaded_state.boards.read().await;
            let rec = guard.get(board_id).unwrap();
            (rec.doc.is_shallow(), rec.doc.len_ops())
        };
        assert!(is_shallow, "reloaded doc above threshold should be shallow");
        assert!(
            ops_after < SHALLOW_SNAPSHOT_OP_THRESHOLD,
            "compacted op count ({ops_after}) should be well below threshold"
        );
        let size_after = fs::metadata(&loro_path).unwrap().len();
        assert!(
            size_after < size_before,
            "shallow snapshot file ({size_after}B) should be smaller than full history ({size_before}B)"
        );

        // New edits after shallow compaction still support Undo/Redo cleanly!
        reloaded_state
            .dispatch_command_with_delta_async(
                board_id,
                BoardCommand::CommitTransform {
                    transforms: vec![ShapeTransform {
                        id: "n1".to_string(),
                        x: 999.0,
                        y: 20.0,
                        width: 160.0,
                        height: 100.0,
                        rotation: 0.0,
                        name: None,
                        text: None,
                    }],
                },
            )
            .await
            .unwrap();
        let (undone, _, _) = reloaded_state.undo_board_async(board_id).await.unwrap();
        assert!(undone.applied);
        assert_eq!(
            undone.snapshot.nodes[0].x,
            (SHALLOW_SNAPSHOT_OP_THRESHOLD + 40) as f64
        );

        let _ = fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn delta_only_dispatch_recovers_from_wal_without_json_flush() {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = std::env::temp_dir().join(format!("fsd-delta-wal-test-{nanos}"));
        let board_id = "board-delta-wal";

        {
            let state = AppState::new(root.clone());
            let (d1, changed1) = state
                .dispatch_command_delta_only_async(
                    board_id,
                    BoardCommand::CreateShape {
                        node: sample_node("n1", 10.0, 20.0),
                    },
                )
                .await
                .unwrap();
            assert!(changed1);
            assert_eq!(d1.added.len(), 1);

            let (d2, changed2) = state
                .dispatch_command_delta_only_async(
                    board_id,
                    BoardCommand::CreateShape {
                        node: sample_node("n2", 30.0, 40.0),
                    },
                )
                .await
                .unwrap();
            assert!(changed2);
            assert_eq!(d2.added.len(), 1);

            let (d3, changed3) = state
                .dispatch_command_delta_only_async(
                    board_id,
                    BoardCommand::CommitTransform {
                        transforms: vec![ShapeTransform {
                            id: "n1".to_string(),
                            x: 123.0,
                            y: 456.0,
                            width: 200.0,
                            height: 150.0,
                            rotation: 15.0,
                            name: None,
                            text: None,
                        }],
                    },
                )
                .await
                .unwrap();
            assert!(changed3);
            assert_eq!(d3.updated.len(), 1);

            let (d4, changed4) = state
                .dispatch_command_delta_only_async(
                    board_id,
                    BoardCommand::DeleteShapes {
                        ids: vec!["n2".to_string()],
                    },
                )
                .await
                .unwrap();
            assert!(changed4);
            assert_eq!(d4.removed_ids, vec!["n2".to_string()]);
            // Deliberately simulate crash: drop state WITHOUT flush_all_sync or schedule_persist!
        }

        let reloaded = AppState::new(root.clone());
        let snapshot = reloaded.open_board_async(board_id).await.unwrap();
        assert_eq!(snapshot.nodes.len(), 1);
        assert_eq!(snapshot.nodes[0].id, "n1");
        assert_eq!(snapshot.nodes[0].x, 123.0);
        assert_eq!(snapshot.nodes[0].y, 456.0);
        assert_eq!(snapshot.nodes[0].width, 200.0);
        assert_eq!(snapshot.nodes[0].rotation, 15.0);

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn delta_loro_sync_matches_full_sync_and_beats_full_scan_on_500_nodes() {
        let mut nodes: Vec<fsd_contract::ShapeNode> = (0..500)
            .map(|i| sample_node(&format!("node-{i}"), i as f64 * 10.0, i as f64 * 5.0))
            .collect();

        let doc_full = LoroDoc::new();
        write_nodes_to_loro(&doc_full, &nodes).unwrap();
        doc_full.commit();

        let doc_delta = LoroDoc::new();
        write_nodes_to_loro(&doc_delta, &nodes).unwrap();
        doc_delta.commit();

        // Update 1 node out of 500
        nodes[250].x = 9999.0;
        nodes[250].y = 8888.0;
        let delta = fsd_contract::BoardDelta {
            added: Vec::new(),
            updated: vec![nodes[250].clone()],
            removed_ids: Vec::new(),
        };

        let t_full = std::time::Instant::now();
        write_nodes_to_loro(&doc_full, &nodes).unwrap();
        doc_full.commit();
        let full_us = t_full.elapsed().as_micros();

        let t_delta = std::time::Instant::now();
        write_delta_to_loro(&doc_delta, &delta).unwrap();
        doc_delta.commit();
        let delta_us = t_delta.elapsed().as_micros();

        let mut full_nodes = read_nodes_from_loro_doc(&doc_full);
        let mut delta_nodes = read_nodes_from_loro_doc(&doc_delta);
        full_nodes.sort_by(|a, b| a.id.cmp(&b.id));
        delta_nodes.sort_by(|a, b| a.id.cmp(&b.id));
        assert_eq!(full_nodes, delta_nodes);
        assert!(
            delta_us * 5 < full_us.max(1),
            "expected delta Loro sync ({delta_us}us) to be >5x faster than full 500-node scan ({full_us}us)"
        );
    }

    #[tokio::test]
    async fn delete_board_async_prevents_schedule_persist_resurrection() {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = std::env::temp_dir().join(format!("fsd-test-no-resurrect-{nanos}"));
        let state = AppState::new(root.clone());
        let board_id = "guest-board";
        let snap = state.open_board_sync(board_id).expect("open_board_sync");
        let board_dir = root.join("boards").join(board_id);
        let doc = BoardDocument {
            nodes: snap.nodes.clone(),
            snapshots: snap.snapshots.clone(),
            tabs: snap.tabs.clone(),
            active_tab_id: snap.active_tab_id.clone(),
        };
        let loro_doc = LoroDoc::new();

        state.schedule_persist(
            board_id.to_string(),
            board_dir.clone(),
            snap.meta.clone(),
            doc,
            loro_doc,
        );
        state
            .delete_board_async(board_id)
            .await
            .expect("delete_board_async");
        assert!(!board_dir.exists());

        tokio::time::sleep(std::time::Duration::from_millis(500)).await;
        assert!(!board_dir.exists(), "deleted board dir was recreated by schedule_persist");
        assert!(!state.board_exists(board_id).await);

        let _ = fs::remove_dir_all(&root);
    }
}


