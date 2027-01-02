export const INVALID_FSD_MESSAGE = "Tệp .fsd không hợp lệ hoặc bị hỏng cấu trúc!" as const;

export const CURRENT_SCHEMA_VERSION = 1 as const;

export const SHAPE_KINDS = [
  "frame",
  "rect",
  "text",
  "button",
  "input",
  "image",
  "navbar",
  "ellipse",
  "triangle",
  "diamond",
  "hexagon",
  "star",
  "note",
] as const;

export type ShapeKind = (typeof SHAPE_KINDS)[number];

export type GradientDirection = "south" | "north" | "east" | "west";
export type ShadowDirection =
  "bottom-right" | "bottom" | "bottom-left" | "right" | "left" | "top-right" | "top" | "top-left";
export type StrokeStyle = "solid" | "dashed" | "dotted";
export type TextAlign = "left" | "center" | "right";
export type VerticalAlign = "top" | "middle" | "bottom";

export interface ShapeStyle {
  fill?: string | null;
  gradientEnabled?: boolean;
  gradientDirection?: GradientDirection;
  gradientColor?: string | null;
  stroke?: string | null;
  strokeStyle?: StrokeStyle;
  strokeWidth: number;
  borderRadius: number;
  shadow?: boolean;
  shadowDirection?: ShadowDirection;
  sketch?: boolean;
  fontFamily?: string;
  fontSize: number;
  fontBold?: boolean;
  fontItalic?: boolean;
  textUnderline?: boolean;
  textStrikethrough?: boolean;
  textAlign?: TextAlign;
  verticalAlign?: VerticalAlign;
  wordWrap?: boolean;
  color?: string | null;
  textBgColor?: string | null;
  textBorderColor?: string | null;
  flipH?: boolean;
  flipV?: boolean;
  opacity: number;
}

export interface ShapeNode {
  id: string;
  kind: ShapeKind;
  x: number;
  y: number;
  width: number;
  height: number;
  rotation: number;
  zIndex: number;
  style: ShapeStyle;
  locked: boolean;
  visible: boolean;
  groupId?: string | null;
  name: string;
  text?: string | null;
  assetRef?: string | null;
}

export interface BoardMeta {
  id: string;
  title: string;
  schemaVersion: number;
  appVersion: string;
  createdAt: string;
  updatedAt: string;
}

export interface DocumentSnapshot {
  id: string;
  createdAt: string;
  label?: string | null;
}

export type SheetComponentProperties = Record<string, Record<string, Record<string, unknown>>>;

export interface TabFile {
  id: string;
  title: string;
  order: number;
  nodes: ShapeNode[];
  snapshots: DocumentSnapshot[];
  sheetProperties?: SheetComponentProperties | null;
}

export interface BoardDocument {
  nodes: ShapeNode[];
  snapshots: DocumentSnapshot[];
  tabs?: TabFile[];
  activeTabId?: string | null;
}

export interface BoardSnapshot {
  meta: BoardMeta;
  nodes: ShapeNode[];
  snapshots: DocumentSnapshot[];
  tabs?: TabFile[];
  activeTabId?: string | null;
}

export interface ShapeStylePatch {
  fill?: string | null;
  gradientEnabled?: boolean;
  gradientDirection?: GradientDirection;
  gradientColor?: string | null;
  stroke?: string | null;
  strokeStyle?: StrokeStyle;
  strokeWidth?: number;
  borderRadius?: number;
  shadow?: boolean;
  shadowDirection?: ShadowDirection;
  sketch?: boolean;
  fontFamily?: string;
  fontSize?: number;
  fontBold?: boolean;
  fontItalic?: boolean;
  textUnderline?: boolean;
  textStrikethrough?: boolean;
  textAlign?: TextAlign;
  verticalAlign?: VerticalAlign;
  wordWrap?: boolean;
  color?: string | null;
  textBgColor?: string | null;
  textBorderColor?: string | null;
  flipH?: boolean;
  flipV?: boolean;
  opacity?: number;
}

export interface ShapePropsPatch {
  style?: ShapeStylePatch;
  locked?: boolean;
  visible?: boolean;
  name?: string;
  text?: string | null;
  assetRef?: string | null;
}

export interface ShapeTransform {
  id: string;
  x: number;
  y: number;
  width: number;
  height: number;
  rotation: number;
  /** Đổi kèm tên lớp trong cùng bước Hoàn tác; bỏ trống là giữ nguyên. */
  name?: string;
  /** Đổi kèm `text` trong cùng bước Hoàn tác; bỏ trống là giữ nguyên. */
  text?: string;
}

export type BoardCommand =
  | { type: "CreateShape"; node: ShapeNode }
  | { type: "CreateShapes"; nodes: ShapeNode[] }
  | { type: "CommitTransform"; transforms: ShapeTransform[] }
  | { type: "UpdateProps"; id: string; patch: ShapePropsPatch }
  | { type: "DeleteShapes"; ids: string[] }
  | { type: "ReorderLayer"; id: string; zIndex: number }
  | { type: "Group"; ids: string[]; groupId?: string | null }
  | { type: "Ungroup"; groupId: string };

export interface BoardDelta {
  added: ShapeNode[];
  updated: ShapeNode[];
  removedIds: string[];
}

export interface CursorPoint {
  x: number;
  y: number;
}

export interface DraggingGhost {
  id: string;
  x: number;
  y: number;
  width?: number | null;
  height?: number | null;
  rotation?: number | null;
}

export interface EphemeralPayload {
  peerId: string;
  peerName: string;
  cursor: CursorPoint | null;
  selectedIds: string[];
  draggingGhost?: DraggingGhost[] | null;
}

export type BoardAccessRole = "can_view" | "can_edit" | "kicked";

export interface OpenFsdResult {
  snapshot: BoardSnapshot;
  role: BoardAccessRole;
  missingAssets: string[];
}

export interface ContractError {
  code: "INVALID_FSD_MANIFEST" | "INVALID_FSD_DOCUMENT" | "UNSUPPORTED_SCHEMA_VERSION";
  message: string;
  detail: string;
}

export type ConflictKind = "field_modified" | "edit_vs_delete" | "delete_vs_edit";

export interface NodeConflict {
  id: string;
  nodeId: string;
  nodeName: string;
  field: string;
  kind: ConflictKind;
  localValue?: unknown;
  remoteValue?: unknown;
  tabId?: string | null;
}

export type ConflictResolution = "keep_local" | "keep_remote" | "auto_merge_all";

export interface ConflictResolutionEntry {
  conflictId: string;
  choice: ConflictResolution;
}

export type StorageWarningKind =
  | "manifest_corrupt"
  | "recovered_from_backup"
  | "recovered_from_wal"
  | "wal_truncated"
  | "corrupt_quarantined";

export interface StorageWarning {
  boardId: string;
  kind: StorageWarningKind;
  message: string;
  detail?: string | null;
}

export interface ExportPngFile {
  filename: string;
  bytes: number[];
}
