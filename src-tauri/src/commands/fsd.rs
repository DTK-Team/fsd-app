use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use fsd_contract::{
    BoardAccessRole, BoardDocument, BoardMeta, BoardSnapshot, ContractError, OpenFsdResult,
    CURRENT_SCHEMA_VERSION,
};
use fsd_core::utils::fsd_archive::{
    collect_referenced_assets, extract_fsd_zip_staged, write_fsd_zip_atomic, ArchiveError,
    ImportError,
};
use fsd_core::utils::save_doc_to_disk;
use fsd_core::utils::{log_error, log_warn};
use loro::{LoroDoc, LoroValue};
use serde::{Deserialize, Serialize};
use specta::Type;
use tauri::Emitter;
use tokio::sync::RwLock;

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct FsdSyncEvent {
    pub board_id: String,
    pub path: String,
    pub ok: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

const LINKED_PATHS_FILE: &str = "linked-fsd-paths.json";
const LINKED_SYNC_DEBOUNCE_MS: u64 = 1200;

fn load_linked_paths(data_root: &Path) -> HashMap<String, PathBuf> {
    let path = data_root.join(LINKED_PATHS_FILE);
    let Ok(raw) = fs::read_to_string(&path) else {
        return HashMap::new();
    };
    match serde_json::from_str::<HashMap<String, PathBuf>>(&raw) {
        Ok(map) => map,
        Err(err) => {
            log_error(&format!("[fsd] không đọc được {LINKED_PATHS_FILE}: {err}"));
            HashMap::new()
        }
    }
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
}

#[derive(Debug, Clone)]
pub struct StoredBoardRecord {
    pub meta: BoardMeta,
    pub document: BoardDocument,
    pub board_dir: PathBuf,
    pub doc: LoroDoc,
}

#[derive(Debug, Clone)]
pub struct AppState {
    pub data_root: PathBuf,
    pub boards: Arc<RwLock<HashMap<String, StoredBoardRecord>>>,
    pub persist_versions: Arc<std::sync::Mutex<HashMap<String, u64>>>,
    pub linked_paths: Arc<RwLock<HashMap<String, PathBuf>>>,
    pub sync_versions: Arc<std::sync::Mutex<HashMap<String, u64>>>,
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
        }
    }

    pub fn local_storage_root(&self) -> PathBuf {
        self.data_root.clone()
    }

    pub fn boards_assets_dir(&self, board_id: &str) -> PathBuf {
        self.data_root.join("boards").join(board_id).join("assets")
    }

    fn persist_linked_paths(&self, map: &HashMap<String, PathBuf>) -> Result<(), String> {
        let json = serde_json::to_string_pretty(map).map_err(|err| err.to_string())?;
        write_file_atomic(&self.data_root.join(LINKED_PATHS_FILE), &json)
    }

    pub async fn get_linked_fsd_path(&self, board_id: &str) -> Result<Option<PathBuf>, String> {
        validate_board_id(board_id)?;
        let guard = self.linked_paths.read().await;
        Ok(guard.get(board_id).cloned())
    }

    pub async fn set_linked_fsd_path(
        &self,
        board_id: &str,
        dest_path: PathBuf,
    ) -> Result<(), String> {
        validate_board_id(board_id)?;
        let mut guard = self.linked_paths.write().await;
        guard.insert(board_id.to_string(), dest_path);
        self.persist_linked_paths(&guard)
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
            let Some(dest_path) = state.linked_paths.read().await.get(&board_id).cloned() else {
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
                Ok(_) => FsdSyncEvent {
                    board_id: board_id.clone(),
                    path: path_display,
                    ok: true,
                    error: None,
                },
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
                    }
                }
            };
            if let Some(handle) = app {
                let _ = handle.emit(&format!("fsd://board/{board_id}/fsd-sync"), event);
            }
        });
    }

    pub fn schedule_persist(
        &self,
        board_id: String,
        board_dir: PathBuf,
        meta: BoardMeta,
        document: BoardDocument,
        doc: LoroDoc,
    ) {
        let version = {
            let mut versions = self
                .persist_versions
                .lock()
                .unwrap_or_else(|e| e.into_inner());
            let entry = versions.entry(board_id.clone()).or_insert(0);
            *entry += 1;
            *entry
        };
        let versions = self.persist_versions.clone();
        let loro_path = board_dir.join("document.loro");
        tauri::async_runtime::spawn(async move {
            tokio::time::sleep(std::time::Duration::from_millis(300)).await;
            let is_latest = {
                let guard = versions.lock().unwrap_or_else(|e| e.into_inner());
                guard.get(&board_id).copied() == Some(version)
            };
            if !is_latest {
                return;
            }
            let board_id_for_json = board_id.clone();
            let doc_for_save = doc.clone();
            let document_for_loro = document.clone();
            let json_res = tokio::task::spawn_blocking(move || {
                persist_board_files(&board_dir, &meta, &document)?;
                sync_loro_from_document(&doc_for_save, &document_for_loro)
            })
            .await;
            match json_res {
                Ok(Err(err)) => {
                    log_error(&format!(
                        "[fsd] lưu JSON/Loro thất bại ({board_id_for_json}): {err}"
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

    pub async fn upsert_board(
        &self,
        meta: BoardMeta,
        document: BoardDocument,
    ) -> Result<PathBuf, String> {
        validate_board_id(&meta.id)?;
        let board_dir = self.data_root.join("boards").join(&meta.id);
        persist_board_files(&board_dir, &meta, &document)?;
        let doc = LoroDoc::new();
        sync_loro_from_document(&doc, &document)?;
        let mut guard = self.boards.write().await;
        guard.insert(
            meta.id.clone(),
            StoredBoardRecord {
                meta,
                document,
                board_dir: board_dir.clone(),
                doc,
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
            if document.tabs.is_none() {
                document.tabs = record.document.tabs.clone();
            }
            if document.active_tab_id.is_none() {
                document.active_tab_id = record.document.active_tab_id.clone();
            }
            let Some(delta) = diff_nodes(&record.document.nodes, &document.nodes) else {
                return Ok(None);
            };
            record.document = document.clone();
            record.meta.updated_at = now_iso_utc();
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
                let manifest_path = path.join("manifest.json");
                if manifest_path.is_file() {
                    if let Ok(raw) = std::fs::read_to_string(&manifest_path) {
                        if let Ok(mut meta) = serde_json::from_str::<BoardMeta>(&raw) {
                            resolve_legacy_meta_timestamps(&path, &mut meta);
                            if !metas.iter().any(|existing| existing.id == meta.id) {
                                metas.push(meta);
                            }
                        }
                    }
                    continue;
                }
                let loro_path = path.join("document.loro");
                if loro_path.is_file() {
                    if let Some(board_id) = path.file_name().and_then(|n| n.to_str()) {
                        if validate_board_id(board_id).is_ok()
                            && !metas.iter().any(|existing| existing.id == board_id)
                        {
                            if let Some((_doc, document)) = try_load_document_from_loro(&loro_path) {
                                let mut meta = build_default_board_record(&self.data_root, board_id).meta;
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
            let record = match load_board_record_from_disk(&self.data_root, board_id)? {
                Some(loaded) => loaded,
                None => {
                    let created = build_default_board_record(&self.data_root, board_id);
                    persist_board_files(&created.board_dir, &created.meta, &created.document)?;
                    created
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
        let trimmed = title.trim();
        let base_title = trimmed
            .strip_suffix(".fsd")
            .or_else(|| trimmed.strip_suffix(".FSD"))
            .unwrap_or(trimmed)
            .trim();
        if base_title.is_empty() {
            return Ok(None);
        }
        let (board_dir, meta) = {
            let mut guard = self.boards.write().await;
            let record = self.ensure_board_record_mut(&mut guard, board_id)?;
            if record.meta.title == base_title {
                return Ok(None);
            }
            record.meta.title = base_title.to_string();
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
        let trimmed = title.trim();
        let base_title = trimmed
            .strip_suffix(".fsd")
            .or_else(|| trimmed.strip_suffix(".FSD"))
            .unwrap_or(trimmed)
            .trim();
        if base_title.is_empty() {
            return Err("Tên board không được để trống".to_string());
        }

        let mut guard = self
            .boards
            .try_write()
            .map_err(|_| "Board state đang bận".to_string())?;
        let record = self.ensure_board_record_mut(&mut guard, board_id)?;
        if record.meta.title == base_title {
            return Ok(record.meta.clone());
        }
        record.meta.title = base_title.to_string();
        record.meta.updated_at = now_iso_utc();
        persist_manifest(&record.board_dir, &record.meta)?;

        Ok(record.meta.clone())
    }

    pub fn delete_board_sync(&self, board_id: &str) -> Result<(), String> {
        validate_board_id(board_id)?;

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
        let mut guard = self.boards.write().await;
        let record = self.ensure_board_record_mut(&mut guard, board_id)?;
        let (mut snapshot, delta) = apply_command_to_record(record, command);
        let has_changes =
            !delta.added.is_empty() || !delta.updated.is_empty() || !delta.removed_ids.is_empty();
        if has_changes {
            record.meta.updated_at = now_iso_utc();
            snapshot.meta.updated_at = record.meta.updated_at.clone();
        }
        let persist_args = has_changes.then(|| {
            (
                record.board_dir.clone(),
                record.meta.clone(),
                record.document.clone(),
                record.doc.clone(),
            )
        });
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
            let _ = sync_loro_from_document(&record.doc, &record.document);
        }

        Ok((snapshot, delta))
    }
}

fn apply_command_to_record(
    record: &mut StoredBoardRecord,
    command: fsd_contract::BoardCommand,
) -> (BoardSnapshot, fsd_contract::BoardDelta) {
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
        fsd_contract::BoardCommand::CommitTransform { transforms } => {
            for t in transforms {
                if let Some(node) = record.document.nodes.iter_mut().find(|n| n.id == t.id) {
                    node.x = t.x;
                    node.y = t.y;
                    node.width = t.width;
                    node.height = t.height;
                    node.rotation = t.rotation;
                    delta.updated.push(node.clone());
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
                record.document.nodes.retain(|n| {
                    if ids.contains(&n.id) {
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
                for node in &mut record.document.nodes {
                    if ids.contains(&node.id) {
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
        title: format!("Board {board_id}"),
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
    StoredBoardRecord {
        meta,
        document,
        board_dir,
        doc,
    }
}

fn validate_board_id(board_id: &str) -> Result<(), String> {
    if board_id.trim().is_empty() {
        return Err("board_id không được rỗng".to_string());
    }
    if board_id.contains('/') || board_id.contains('\\') || board_id.contains("..") {
        return Err("board_id không hợp lệ".to_string());
    }
    Ok(())
}

fn write_file_atomic(path: &Path, content: &str) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let tmp_name = path
        .file_name()
        .map(|name| format!("{}.tmp", name.to_string_lossy()))
        .unwrap_or_else(|| "file.tmp".to_string());
    let tmp_path = path.with_file_name(tmp_name);
    fs::write(&tmp_path, content).map_err(|e| e.to_string())?;
    fs::rename(&tmp_path, path).map_err(|e| e.to_string())?;
    Ok(())
}

fn persist_manifest(board_dir: &Path, meta: &BoardMeta) -> Result<(), String> {
    let json = serde_json::to_string_pretty(meta).map_err(|e| e.to_string())?;
    write_file_atomic(&board_dir.join("manifest.json"), &json)
}

fn persist_board_files(
    board_dir: &Path,
    meta: &BoardMeta,
    document: &BoardDocument,
) -> Result<(), String> {
    persist_manifest(board_dir, meta)?;
    let doc_json = serde_json::to_string_pretty(document).map_err(|e| e.to_string())?;
    write_file_atomic(&board_dir.join("document.json"), &doc_json)
}

fn try_load_document_from_loro(loro_path: &Path) -> Option<(LoroDoc, BoardDocument)> {
    let bytes = fs::read(loro_path).ok()?;
    let doc = LoroDoc::new();
    doc.import(&bytes).ok()?;
    let deep = doc.get_map("document").get_deep_value();
    let val = serde_json::to_value(deep).ok()?;
    let payload = val.get("payload")?.clone();
    let document: BoardDocument = serde_json::from_value(payload).ok()?;
    Some((doc, document))
}

fn load_board_record_from_disk(
    data_root: &Path,
    board_id: &str,
) -> Result<Option<StoredBoardRecord>, String> {
    validate_board_id(board_id)?;
    let board_dir = data_root.join("boards").join(board_id);
    let manifest_path = board_dir.join("manifest.json");
    let document_path = board_dir.join("document.json");
    let loro_path = board_dir.join("document.loro");

    if manifest_path.is_file() && document_path.is_file() {
        let mut meta: BoardMeta =
            serde_json::from_str(&fs::read_to_string(&manifest_path).map_err(|e| e.to_string())?)
                .map_err(|e| e.to_string())?;
        resolve_legacy_meta_timestamps(&board_dir, &mut meta);
        let document: BoardDocument =
            serde_json::from_str(&fs::read_to_string(&document_path).map_err(|e| e.to_string())?)
                .map_err(|e| e.to_string())?;

        let doc = LoroDoc::new();
        sync_loro_from_document(&doc, &document)?;
        return Ok(Some(StoredBoardRecord {
            meta,
            document,
            board_dir,
            doc,
        }));
    }

    if loro_path.is_file() {
        if let Some((doc, document)) = try_load_document_from_loro(&loro_path) {
            let mut meta: BoardMeta = if manifest_path.is_file() {
                serde_json::from_str(
                    &fs::read_to_string(&manifest_path).map_err(|e| e.to_string())?,
                )
                .unwrap_or_else(|_| build_default_board_record(data_root, board_id).meta)
            } else {
                let mut fallback = build_default_board_record(data_root, board_id).meta;
                if let Some(mtime) = latest_board_mtime_iso(&board_dir) {
                    fallback.created_at = mtime.clone();
                    fallback.updated_at = mtime;
                }
                fallback
            };
            resolve_legacy_meta_timestamps(&board_dir, &mut meta);
            let _ = persist_board_files(&board_dir, &meta, &document);
            return Ok(Some(StoredBoardRecord {
                meta,
                document,
                board_dir,
                doc,
            }));
        }
    }

    Ok(None)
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
            guard.insert(
                default_meta.id.clone(),
                StoredBoardRecord {
                    meta: default_meta,
                    document: default_doc,
                    board_dir,
                    doc,
                },
            );
        }
        state
    }
}

// Lỗi IPC trả về cho Frontend khi xuất `.fsd` thất bại.
#[derive(Debug, Clone, Serialize, Type)]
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
    default_name: String,
) -> Result<Option<String>, String> {
    use tauri_plugin_dialog::DialogExt;

    let file_name = sanitize_default_fsd_filename(&default_name);
    let (tx, rx) = tokio::sync::oneshot::channel();
    app.dialog()
        .file()
        .set_title("Lưu tệp .fsd")
        .add_filter("DrawTeam FSD", &["fsd"])
        .set_file_name(&file_name)
        .save_file(move |picked| {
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
        .add_filter("DrawTeam FSD", &["fsd"])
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
        write_fsd_zip_atomic(
            &out_path,
            &manifest_json,
            &document_json,
            &reference_assets,
            |entry| bundle.read_asset_bytes(entry),
        )
    })
    .await
    .map_err(|err| ExportFsdError::Io {
        message: err.to_string(),
    })??;

    Ok(dest_path)
}

// Lấy đường dẫn file `.fsd` đang liên kết với board (nếu có).
#[tauri::command]
pub async fn get_linked_fsd_path(
    state: tauri::State<'_, AppState>,
    board_id: String,
) -> Result<Option<String>, String> {
    state
        .get_linked_fsd_path(&board_id)
        .await
        .map(|opt| opt.map(|path| path.to_string_lossy().into_owned()))
}

// Xuất board hiện tại ra tệp `.fsd` (ZIP) trên luồng blocking và liên kết đường dẫn đích cho auto-sync.
#[tauri::command]
pub async fn export_fsd_archive(
    state: tauri::State<'_, AppState>,
    board_id: String,
    dest_path: PathBuf,
) -> Result<(), ExportFsdError> {
    // Hủy mọi tác vụ auto-sync đang debounce để tránh ghi đè dữ liệu cũ.
    let _gen = state.next_sync_generation(&board_id);
    let written_path = write_board_fsd_archive(&state, &board_id, dest_path).await?;
    state
        .set_linked_fsd_path(&board_id, written_path)
        .await
        .map_err(|message| ExportFsdError::Io { message })?;
    Ok(())
}

fn serialize_pretty<T: Serialize>(value: &T) -> Result<String, ExportFsdError> {
    serde_json::to_string_pretty(value).map_err(|err| ExportFsdError::Io {
        message: err.to_string(),
    })
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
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

    // Commit asset + lưu board record vào AppState.
    let board_assets_dir = state.boards_assets_dir(&package.meta.id);
    fsd_core::core::FSDCore::commit_staged_assets_atomic(&package, &board_assets_dir)
        .map_err(|err| OpenFsdError::Io {
            message: err.to_string(),
        })?;

    let snapshot = BoardSnapshot {
        meta: package.meta.clone(),
        nodes: package.document.nodes.clone(),
        snapshots: package.document.snapshots.clone(),
        tabs: package.document.tabs.clone(),
        active_tab_id: package.document.active_tab_id.clone(),
    };

    state
        .upsert_board(package.meta.clone(), package.document.clone())
        .await
        .map_err(|message| OpenFsdError::Io { message })?;

    state
        .set_linked_fsd_path(&package.meta.id, linked_path)
        .await
        .map_err(|message| OpenFsdError::Io { message })?;

    Ok(OpenFsdResult {
        snapshot,
        role: BoardAccessRole::CanEdit,
        missing_assets: package.missing_assets,
    })
}

fn sync_loro_from_document(doc: &LoroDoc, document: &BoardDocument) -> Result<(), String> {
    let root = doc.get_map("document");
    let raw = serde_json::to_value(document).map_err(|e| e.to_string())?;
    let loro_val: LoroValue = serde_json::from_value(raw).map_err(|e| e.to_string())?;
    root.insert("payload", loro_val).map_err(|e| e.to_string())?;
    doc.commit();
    Ok(())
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
        let state = AppState::new(std::env::temp_dir().join("fsd-test-delta"));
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
        let deep = loro_doc.get_map("document").get_deep_value();
        let json = serde_json::to_value(deep).expect("serialize loro");
        assert!(json["payload"]["nodes"].as_array().is_some_and(|a| a.len() == 1));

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
}


