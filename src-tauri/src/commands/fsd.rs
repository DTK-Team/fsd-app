use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use fsd_contract::{
    BoardAccessRole, BoardDocument, BoardMeta, BoardSnapshot, ContractError, OpenFsdResult,
    CURRENT_SCHEMA_VERSION,
};
use fsd_core::utils::fsd_archive::{
    collect_referenced_assets, extract_fsd_zip_staged, write_fsd_zip_atomic, ArchiveError,
    ImportError,
};
use fsd_core::utils::save_doc_to_disk;
use loro::{LoroDoc, LoroValue};
use serde::{Deserialize, Serialize};
use specta::Type;
use tokio::sync::RwLock;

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
}

impl AppState {
    pub fn new(data_root: PathBuf) -> Self {
        Self {
            data_root,
            boards: Arc::new(RwLock::new(HashMap::new())),
        }
    }

    pub fn local_storage_root(&self) -> PathBuf {
        self.data_root.clone()
    }

    pub fn boards_assets_dir(&self, board_id: &str) -> PathBuf {
        self.data_root.join("boards").join(board_id).join("assets")
    }

    pub async fn upsert_board(&self, meta: BoardMeta, document: BoardDocument) -> PathBuf {
        let board_dir = self.data_root.join("boards").join(&meta.id);
        let _ = persist_board_files(&board_dir, &meta, &document);
        let doc = LoroDoc::new();
        let _ = sync_loro_from_document(&doc, &document);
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
        board_dir
    }

    pub async fn apply_remote_document(&self, board_id: &str, mut document: BoardDocument) -> Result<(), String> {
        validate_board_id(board_id)?;
        let (board_dir, meta, doc) = {
            let mut guard = self.boards.write().await;
            let record = self.ensure_board_record_mut(&mut guard, board_id)?;
            if document.tabs.is_none() {
                document.tabs = record.document.tabs.clone();
            }
            if document.active_tab_id.is_none() {
                document.active_tab_id = record.document.active_tab_id.clone();
            }
            record.document = document.clone();
            sync_loro_from_document(&record.doc, &record.document)?;
            (record.board_dir.clone(), record.meta.clone(), record.doc.clone())
        };
        schedule_persist_board(board_id.to_string(), board_dir, meta, document, doc);
        Ok(())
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
                        if let Ok(meta) = serde_json::from_str::<BoardMeta>(&raw) {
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
                                let meta = build_default_board_record(&self.data_root, board_id).meta;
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
        record.meta.title = base_title.to_string();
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
        Ok(())
    }

    pub fn dispatch_command_sync(
        &self,
        board_id: &str,
        command: fsd_contract::BoardCommand,
    ) -> Result<BoardSnapshot, String> {
        let (snapshot, _) = self.dispatch_command_with_delta(board_id, command)?;
        Ok(snapshot)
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

        let has_changes = !delta.added.is_empty()
            || !delta.updated.is_empty()
            || !delta.removed_ids.is_empty();
        if has_changes {
            let _ = sync_loro_from_document(&record.doc, &record.document);
        }

        let snapshot = BoardSnapshot {
            meta: record.meta.clone(),
            nodes: record.document.nodes.clone(),
            snapshots: record.document.snapshots.clone(),
            tabs: record.document.tabs.clone(),
            active_tab_id: record.document.active_tab_id.clone(),
        };
        Ok((snapshot, delta))
    }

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

fn build_default_board_record(data_root: &Path, board_id: &str) -> StoredBoardRecord {
    let board_dir = data_root.join("boards").join(board_id);
    let now = "2026-12-24T00:00:00Z".to_string();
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
        let meta: BoardMeta =
            serde_json::from_str(&fs::read_to_string(&manifest_path).map_err(|e| e.to_string())?)
                .map_err(|e| e.to_string())?;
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
            let meta: BoardMeta = if manifest_path.is_file() {
                serde_json::from_str(
                    &fs::read_to_string(&manifest_path).map_err(|e| e.to_string())?,
                )
                .unwrap_or_else(|_| build_default_board_record(data_root, board_id).meta)
            } else {
                build_default_board_record(data_root, board_id).meta
            };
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
        let default_meta = BoardMeta {
            id: "default".to_string(),
            title: "Untitled Board".to_string(),
            schema_version: CURRENT_SCHEMA_VERSION,
            app_version: env!("CARGO_PKG_VERSION").to_string(),
            created_at: "2026-12-24T00:00:00Z".to_string(),
            updated_at: "2026-12-24T00:00:00Z".to_string(),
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
    Contract(String),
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
        Self::Contract(err.to_string())
    }
}

// Xuất board hiện tại ra tệp `.fsd` (ZIP) trên luồng blocking để không chặn UI/async runtime.
#[tauri::command]
pub async fn export_fsd_archive(
    state: tauri::State<'_, AppState>,
    board_id: String,
    dest_path: PathBuf,
) -> Result<(), ExportFsdError> {
    let bundle = state
        .build_fsd_bundle(&board_id)
        .await
        .map_err(|err| ExportFsdError::Io {
            message: err.to_string(),
        })?;

    let reference_assets = collect_referenced_assets(&bundle.document)?;
    let manifest_json = serialize_pretty(&bundle.meta)?;
    let document_json = serialize_pretty(&bundle.document)?;

    // File I/O và nén ZIP chạy trong spawn_blocking để giữ nhịp phản hồi của Tauri.
    tauri::async_runtime::spawn_blocking(move || {
        write_fsd_zip_atomic(
            &dest_path,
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
    Contract(String),
    Security { message: String },
    Io { message: String },
}

// Mở tệp `.fsd` an toàn; mặc định `CanEdit` cho mở local, RBAC ép khi vào Team Space.
#[tauri::command]
pub async fn open_fsd_archive(
    state: tauri::State<'_, AppState>,
    archive_path: PathBuf,
) -> Result<OpenFsdResult, OpenFsdError> {
    let storage_root = state.local_storage_root();
    let package = tauri::async_runtime::spawn_blocking(move || {
        extract_fsd_zip_staged(&archive_path, &storage_root)
    })
    .await
    .map_err(|err| OpenFsdError::Io {
        message: err.to_string(),
    })?
    .map_err(|err| match err {
        ImportError::Contract(c) => OpenFsdError::Contract(c.to_string()),
        ImportError::Security(message) => OpenFsdError::Security { message },
        ImportError::Io(message) => OpenFsdError::Io { message },
    })?;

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
        .await;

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

// Ghi snapshot ra đĩa ngoài RwLock để tránh giữ lock xuyên suốt I/O.
pub fn schedule_persist_board(
    board_id: String,
    board_dir: PathBuf,
    meta: BoardMeta,
    document: BoardDocument,
    doc: LoroDoc,
) {
    let loro_path = board_dir.join("document.loro");
    tauri::async_runtime::spawn(async move {
        if let Err(err) = persist_board_files(&board_dir, &meta, &document) {
            eprintln!("[fsd] lưu JSON thất bại ({board_id}): {err}");
        }
        if let Err(err) = save_doc_to_disk(&doc, &loro_path).await {
            eprintln!("[fsd] lưu Loro thất bại ({board_id}): {err}");
        }
    });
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
}


