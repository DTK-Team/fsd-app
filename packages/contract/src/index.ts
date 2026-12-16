export const INVALID_FSD_MESSAGE =
  "Tệp .fsd không hợp lệ hoặc bị hỏng cấu trúc!" as const;

export const CURRENT_SCHEMA_VERSION = 1 as const;

export const SHAPE_KINDS = [
  "frame",
  "rect",
  "text",
  "button",
  "input",
  "image",
  "navbar",
] as const;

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
  data?: string | null;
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

export type BoardCommand =
  | { type: "CreateShape"; node: ShapeNode }
  | {
      type: "CommitTransform";
      id: string;
      x: number;
      y: number;
      width: number;
      height: number;
      rotation: number;
    }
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

const MANIFEST_KEYS = new Set([
  "id",
  "title",
  "schemaVersion",
  "appVersion",
  "createdAt",
  "updatedAt",
]);

function isNonEmptyString(value: unknown): value is string {
  return typeof value === "string" && value.trim().length > 0;
}

function isIsoDateTime(value: unknown): value is string {
  return (
    typeof value === "string" &&
    value.length >= 20 &&
    value[4] === "-" &&
    value[7] === "-" &&
    value[10] === "T" &&
    !Number.isNaN(Date.parse(value))
  );
}

export function validateBoardMeta(input: unknown): BoardMeta {
  if (typeof input !== "object" || input === null || Array.isArray(input)) {
    throw createManifestError("Manifest must be a JSON object");
  }
  const obj = input as Record<string, unknown>;
  for (const key of Object.keys(obj)) {
    if (!MANIFEST_KEYS.has(key)) {
      throw createManifestError(`Unknown manifest field: ${key}`);
    }
  }
  if (
    typeof obj.schemaVersion !== "number" ||
    !Number.isInteger(obj.schemaVersion) ||
    obj.schemaVersion < CURRENT_SCHEMA_VERSION
  ) {
    throw createManifestError(
      `schemaVersion must be an integer >= ${CURRENT_SCHEMA_VERSION}`,
    );
  }
  if (
    !isNonEmptyString(obj.id) ||
    !isNonEmptyString(obj.title) ||
    !isNonEmptyString(obj.appVersion) ||
    !isIsoDateTime(obj.createdAt) ||
    !isIsoDateTime(obj.updatedAt)
  ) {
    throw createManifestError(
      "Required manifest fields must be valid non-empty strings",
    );
  }

  return {
    id: obj.id,
    title: obj.title,
    schemaVersion: obj.schemaVersion,
    appVersion: obj.appVersion,
    createdAt: obj.createdAt,
    updatedAt: obj.updatedAt,
  };
}

function createManifestError(detail: string): ContractError {
  return {
    code: "INVALID_FSD_MANIFEST",
    message: INVALID_FSD_MESSAGE,
    detail,
  };
}
