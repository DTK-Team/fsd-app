export const INVALID_FSD_MESSAGE = "Tệp .fsd không hợp lệ hoặc bị hỏng cấu trúc!" as const;

export const CURRENT_SCHEMA_VERSION = 1 as const;

export const SHAPE_KINDS = ["frame", "rect", "text", "button", "input", "image", "navbar"] as const;

export type ShapeKind = (typeof SHAPE_KINDS)[number];

export interface ShapeStyle {
  fill?: string | null;
  stroke?: string | null;
  strokeWidth: number;
  borderRadius: number;
  fontSize: number;
  color?: string | null;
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

export interface BoardDocument {
  nodes: ShapeNode[];
  snapshots: DocumentSnapshot[];
}

export interface BoardSnapshot {
  meta: BoardMeta;
  nodes: ShapeNode[];
  snapshots: DocumentSnapshot[];
}

export interface ShapeStylePatch {
  fill?: string | null;
  stroke?: string | null;
  strokeWidth?: number;
  borderRadius?: number;
  fontSize?: number;
  color?: string | null;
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
}

export type BoardCommand =
  | { type: "CreateShape"; node: ShapeNode }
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

export interface ContractError {
  code: "INVALID_FSD_MANIFEST" | "INVALID_FSD_DOCUMENT";
  message: string;
  detail: string;
}
