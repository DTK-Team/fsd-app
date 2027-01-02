use serde::{Deserialize, Serialize};
use std::fmt;

/// Error message required by DRA-3 AC2 when a `.fsd` manifest is invalid or corrupted.
pub const INVALID_FSD_MESSAGE: &str = "Tệp .fsd không hợp lệ hoặc bị hỏng cấu trúc!";

/// Minimum supported `schemaVersion` for `.fsd` manifests.
pub const CURRENT_SCHEMA_VERSION: u32 = 1;

/// Machine-readable contract validation error returned to Tauri IPC callers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ContractError {
    pub code: &'static str,
    pub message: &'static str,
    pub detail: String,
}

impl ContractError {
    pub fn invalid_manifest(detail: impl Into<String>) -> Self {
        Self {
            code: "INVALID_FSD_MANIFEST",
            message: INVALID_FSD_MESSAGE,
            detail: detail.into(),
        }
    }

    pub fn invalid_document(detail: impl Into<String>) -> Self {
        Self {
            code: "INVALID_FSD_DOCUMENT",
            message: INVALID_FSD_MESSAGE,
            detail: detail.into(),
        }
    }

    pub fn unsupported_schema_version(detail: impl Into<String>) -> Self {
        Self {
            code: "UNSUPPORTED_SCHEMA_VERSION",
            message: INVALID_FSD_MESSAGE,
            detail: detail.into(),
        }
    }
}

impl fmt::Display for ContractError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "[{}] {}: {}", self.code, self.message, self.detail)
    }
}

impl std::error::Error for ContractError {}

/// Supported v1 wireframe block kinds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ShapeKind {
    Frame,
    Rect,
    Text,
    Button,
    Input,
    Image,
    Navbar,
    Ellipse,
    Triangle,
    Diamond,
    Hexagon,
    Star,
    Note,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum GradientDirection {
    South,
    North,
    East,
    West,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ShadowDirection {
    BottomRight,
    Bottom,
    BottomLeft,
    Right,
    Left,
    TopRight,
    Top,
    TopLeft,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum StrokeStyle {
    Solid,
    Dashed,
    Dotted,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TextAlign {
    Left,
    Center,
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum VerticalAlign {
    Top,
    Middle,
    Bottom,
}

/// Visual styling properties shared across all v1 `ShapeNode` variants.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ShapeStyle {
    #[serde(default)]
    pub fill: Option<String>,
    #[serde(default)]
    pub gradient_enabled: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gradient_direction: Option<GradientDirection>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gradient_color: Option<String>,
    #[serde(default)]
    pub stroke: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stroke_style: Option<StrokeStyle>,
    pub stroke_width: f64,
    pub border_radius: f64,
    #[serde(default)]
    pub shadow: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shadow_direction: Option<ShadowDirection>,
    #[serde(default)]
    pub sketch: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub font_family: Option<String>,
    pub font_size: f64,
    #[serde(default)]
    pub font_bold: bool,
    #[serde(default)]
    pub font_italic: bool,
    #[serde(default)]
    pub text_underline: bool,
    #[serde(default)]
    pub text_strikethrough: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text_align: Option<TextAlign>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vertical_align: Option<VerticalAlign>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub word_wrap: Option<bool>,
    #[serde(default)]
    pub color: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text_bg_color: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text_border_color: Option<String>,
    #[serde(default)]
    pub flip_h: bool,
    #[serde(default)]
    pub flip_v: bool,
    pub opacity: f64,
}

/// A single flat wireframe node rendered on Konva and stored in `document.json`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ShapeNode {
    pub id: String,
    pub kind: ShapeKind,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    #[serde(default)]
    pub rotation: f64,
    pub z_index: i32,
    pub style: ShapeStyle,
    pub locked: bool,
    pub visible: bool,
    #[serde(default)]
    pub group_id: Option<String>,
    pub name: String,
    #[serde(default)]
    pub text: Option<String>,
    #[serde(default)]
    pub asset_ref: Option<String>,
}

/// Lightweight board metadata stored in `manifest.json` for fast Home listing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BoardMeta {
    pub id: String,
    pub title: String,
    pub schema_version: u32,
    pub app_version: String,
    pub created_at: String,
    pub updated_at: String,
}

/// Saved point-in-time snapshot entry inside `document.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DocumentSnapshot {
    pub id: String,
    pub created_at: String,
    #[serde(default)]
    pub label: Option<String>,
}

/// A tab-level wireframe file contained inside a `.fsd` archive.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TabFile {
    pub id: String,
    pub title: String,
    pub order: u32,
    pub nodes: Vec<ShapeNode>,
    pub snapshots: Vec<DocumentSnapshot>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sheet_properties: Option<
        std::collections::BTreeMap<String, std::collections::BTreeMap<String, serde_json::Value>>,
    >,
}

/// Persistent canvas content stored in `document.json`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BoardDocument {
    pub nodes: Vec<ShapeNode>,
    pub snapshots: Vec<DocumentSnapshot>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tabs: Option<Vec<TabFile>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active_tab_id: Option<String>,
}

/// Access role enforced when opening a board in Team Space.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BoardAccessRole {
    CanView,
    CanEdit,
    Kicked,
}

/// Full runtime IPC payload sent from Rust to Vue when opening a board.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BoardSnapshot {
    pub meta: BoardMeta,
    pub nodes: Vec<ShapeNode>,
    pub snapshots: Vec<DocumentSnapshot>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tabs: Option<Vec<TabFile>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active_tab_id: Option<String>,
}

/// Result returned when opening a `.fsd` archive with asset/RBAC diagnostics.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OpenFsdResult {
    pub snapshot: BoardSnapshot,
    pub role: BoardAccessRole,
    #[serde(default)]
    pub missing_assets: Vec<String>,
}

fn deserialize_double_option<'de, T, D>(deserializer: D) -> Result<Option<Option<T>>, D::Error>
where
    T: Deserialize<'de>,
    D: serde::Deserializer<'de>,
{
    Deserialize::deserialize(deserializer).map(Some)
}

/// Partial style patch used by `ShapePropsPatch`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ShapeStylePatch {
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "deserialize_double_option"
    )]
    pub fill: Option<Option<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gradient_enabled: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gradient_direction: Option<GradientDirection>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "deserialize_double_option"
    )]
    pub gradient_color: Option<Option<String>>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "deserialize_double_option"
    )]
    pub stroke: Option<Option<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stroke_style: Option<StrokeStyle>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stroke_width: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub border_radius: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shadow: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shadow_direction: Option<ShadowDirection>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sketch: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub font_family: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub font_size: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub font_bold: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub font_italic: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text_underline: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text_strikethrough: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text_align: Option<TextAlign>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vertical_align: Option<VerticalAlign>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub word_wrap: Option<bool>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "deserialize_double_option"
    )]
    pub color: Option<Option<String>>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "deserialize_double_option"
    )]
    pub text_bg_color: Option<Option<String>>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "deserialize_double_option"
    )]
    pub text_border_color: Option<Option<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub flip_h: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub flip_v: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub opacity: Option<f64>,
}

/// Partial property patch used by `BoardCommand::UpdateProps`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ShapePropsPatch {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub style: Option<ShapeStylePatch>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub locked: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub visible: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "deserialize_double_option"
    )]
    pub text: Option<Option<String>>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "deserialize_double_option"
    )]
    pub asset_ref: Option<Option<String>>,
}

/// Geometry snapshot of a single shape committed on `dragend`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ShapeTransform {
    pub id: String,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    pub rotation: f64,
    /// Sets `name` in the same undo step as the geometry; absent keeps it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Sets `text` in the same undo step as the geometry; absent keeps it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
}

/// Durable state mutations dispatched from Vue to the Rust command dispatcher.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "PascalCase")]
pub enum BoardCommand {
    #[serde(rename_all = "camelCase")]
    CreateShape { node: ShapeNode },
    /// Tạo cả loạt khối (dán, nhân bản, component ghép): một lần ghi, một delta, một bước undo.
    #[serde(rename_all = "camelCase")]
    CreateShapes { nodes: Vec<ShapeNode> },
    #[serde(rename_all = "camelCase")]
    CommitTransform { transforms: Vec<ShapeTransform> },
    #[serde(rename_all = "camelCase")]
    UpdateProps { id: String, patch: ShapePropsPatch },
    #[serde(rename_all = "camelCase")]
    DeleteShapes { ids: Vec<String> },
    #[serde(rename_all = "camelCase")]
    ReorderLayer { id: String, z_index: i32 },
    #[serde(rename_all = "camelCase")]
    Group {
        ids: Vec<String>,
        #[serde(default)]
        group_id: Option<String>,
    },
    #[serde(rename_all = "camelCase")]
    Ungroup { group_id: String },
}

/// Incremental state delta emitted from Rust to Vue during runtime sync.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BoardDelta {
    #[serde(default)]
    pub added: Vec<ShapeNode>,
    #[serde(default)]
    pub updated: Vec<ShapeNode>,
    #[serde(default)]
    pub removed_ids: Vec<String>,
}

/// 2D pointer coordinates for ephemeral peer presence.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CursorPoint {
    pub x: f64,
    pub y: f64,
}

/// Lightweight drag preview broadcast over P2P before `CommitTransform`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DraggingGhost {
    pub id: String,
    pub x: f64,
    pub y: f64,
    #[serde(default)]
    pub width: Option<f64>,
    #[serde(default)]
    pub height: Option<f64>,
    #[serde(default)]
    pub rotation: Option<f64>,
}

/// Transient peer presence state emitted to Vue without persistence.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EphemeralPayload {
    pub peer_id: String,
    pub peer_name: String,
    #[serde(default)]
    pub cursor: Option<CursorPoint>,
    #[serde(default)]
    pub selected_ids: Vec<String>,
    #[serde(default)]
    pub dragging_ghost: Option<Vec<DraggingGhost>>,
}

/// Classification of a true 3-way CRDT merge conflict after common ancestor.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConflictKind {
    FieldModified,
    EditVsDelete,
    DeleteVsEdit,
}

/// Single node/field conflict surfaced in the GitHub-style Diff View (`TC-18`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NodeConflict {
    pub id: String,
    pub node_id: String,
    pub node_name: String,
    pub field: String,
    pub kind: ConflictKind,
    #[serde(default)]
    pub local_value: Option<serde_json::Value>,
    #[serde(default)]
    pub remote_value: Option<serde_json::Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tab_id: Option<String>,
}

/// User choice for resolving a merge conflict in Diff View.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConflictResolution {
    KeepLocal,
    KeepRemote,
    AutoMergeAll,
}

/// Resolution entry pairing a conflict ID with the user's chosen resolution.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConflictResolutionEntry {
    pub conflict_id: String,
    pub choice: ConflictResolution,
}

/// Category of storage recovery or corruption warning emitted by the backend.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StorageWarningKind {
    ManifestCorrupt,
    RecoveredFromBackup,
    RecoveredFromWal,
    WalTruncated,
    CorruptQuarantined,
}

/// User-visible storage diagnostic warning shown on HomeView / EditorView.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StorageWarning {
    pub board_id: String,
    pub kind: StorageWarningKind,
    pub message: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
}

/// Single PNG file payload passed from frontend to backend for batch export.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportPngFile {
    pub filename: String,
    pub bytes: Vec<u8>,
}

/// Parses and validates `manifest.json` (`BoardMeta`).
///
/// Rejects missing `schemaVersion`, version `0`, unknown fields, or empty/malformed metadata
/// with `INVALID_FSD_MANIFEST` and the user-facing error message.
pub fn parse_manifest(json: &str) -> Result<BoardMeta, ContractError> {
    let meta: BoardMeta = serde_json::from_str(json)
        .map_err(|err| ContractError::invalid_manifest(err.to_string()))?;

    if meta.schema_version < CURRENT_SCHEMA_VERSION {
        return Err(ContractError::invalid_manifest(format!(
            "schemaVersion must be >= {CURRENT_SCHEMA_VERSION}, got {}",
            meta.schema_version
        )));
    }
    if meta.schema_version > CURRENT_SCHEMA_VERSION {
        return Err(ContractError::unsupported_schema_version(format!(
            "schemaVersion {} is newer than supported version {CURRENT_SCHEMA_VERSION}",
            meta.schema_version
        )));
    }
    if meta.id.trim().is_empty()
        || meta.title.trim().is_empty()
        || meta.app_version.trim().is_empty()
        || !meta.created_at.contains('T')
        || !meta.updated_at.contains('T')
    {
        return Err(ContractError::invalid_manifest(
            "Required manifest fields must be valid and non-empty",
        ));
    }

    Ok(meta)
}

/// Parses and validates `document.json` (`BoardDocument`).
pub fn parse_document(json: &str) -> Result<BoardDocument, ContractError> {
    let doc: BoardDocument = serde_json::from_str(json)
        .map_err(|err| ContractError::invalid_document(err.to_string()))?;

    for node in &doc.nodes {
        validate_shape_node(node)?;
    }

    if let Some(tabs) = &doc.tabs {
        for tab in tabs {
            if tab.id.trim().is_empty() {
                return Err(ContractError::invalid_document(
                    "TabFile.id must not be empty",
                ));
            }
            if tab.title.trim().is_empty() {
                return Err(ContractError::invalid_document(format!(
                    "TabFile '{}' title must not be empty",
                    tab.id
                )));
            }
            for node in &tab.nodes {
                validate_shape_node(node)?;
            }
            if let Some(sheet_props) = &tab.sheet_properties {
                for (sheet_id, components) in sheet_props {
                    if sheet_id.trim().is_empty() {
                        return Err(ContractError::invalid_document(
                            "sheetProperties sheet_id must not be empty",
                        ));
                    }
                    for (component_id, props) in components {
                        if component_id.trim().is_empty() {
                            return Err(ContractError::invalid_document(
                                format!("sheetProperties component_id must not be empty in sheet '{sheet_id}'"),
                            ));
                        }
                        match props {
                            serde_json::Value::Object(map) if map.is_empty() => {
                                return Err(ContractError::invalid_document(format!(
                                    "sheetProperties entry must not be empty for '{sheet_id}/{component_id}'"
                                )));
                            }
                            serde_json::Value::Null => {
                                return Err(ContractError::invalid_document(format!(
                                    "sheetProperties entry must not be null for '{sheet_id}/{component_id}'"
                                )));
                            }
                            _ => {}
                        }
                    }
                }
            }
        }
    }

    Ok(doc)
}

/// Validates a single `ShapeNode` against v1 contract constraints.
pub fn validate_shape_node(node: &ShapeNode) -> Result<(), ContractError> {
    if node.id.trim().is_empty() {
        return Err(ContractError::invalid_document(
            "ShapeNode.id must not be empty",
        ));
    }
    if node.width < 0.0 || node.height < 0.0 {
        return Err(ContractError::invalid_document(format!(
            "ShapeNode '{}' has negative dimensions",
            node.id
        )));
    }
    if node.style.stroke_width < 0.0 || node.style.border_radius < 0.0 || node.style.font_size < 1.0
    {
        return Err(ContractError::invalid_document(format!(
            "ShapeNode '{}' has invalid style metrics",
            node.id
        )));
    }
    if !(0.0..=1.0).contains(&node.style.opacity) {
        return Err(ContractError::invalid_document(format!(
            "ShapeNode '{}' opacity must be between 0.0 and 1.0",
            node.id
        )));
    }
    Ok(())
}
