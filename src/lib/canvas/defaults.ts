import type { ShapeKind, ShapeNode, ShapeStyle } from "@fsd/contract";
import { makeId } from "./id";
import { NODE_COLORS } from "./tokens";

// TODO(DRA-4): kích thước/tên mặc định là đề xuất; frame dùng preset Desktop (Mobile 390x844).
export const DEFAULT_SIZE: Record<ShapeKind, { width: number; height: number }> = {
  frame: { width: 1440, height: 900 },
  rect: { width: 160, height: 100 },
  text: { width: 38, height: 16 },
  button: { width: 120, height: 40 },
  input: { width: 240, height: 40 },
  image: { width: 240, height: 160 },
  navbar: { width: 1280, height: 64 },
  ellipse: { width: 180, height: 110 },
  triangle: { width: 120, height: 104 },
  diamond: { width: 120, height: 120 },
  hexagon: { width: 104, height: 120 },
  star: { width: 120, height: 114 },
  note: { width: 180, height: 90 },
};

const KIND_LABEL: Record<ShapeKind, string> = {
  frame: "Frame",
  rect: "Rect",
  text: "Text",
  button: "Button",
  input: "Input",
  image: "Image",
  navbar: "Brand",
  ellipse: "Ellipse",
  triangle: "Triangle",
  diamond: "Diamond",
  hexagon: "Hexagon",
  star: "Star",
  note: "Note",
};

export const DEFAULT_TEXT: Partial<Record<ShapeKind, string>> = {
  text: "Text",
  button: "Button",
  input: "Placeholder",
  navbar: "Brand",
};

const BASE_STYLE: ShapeStyle = {
  fill: null,
  stroke: null,
  strokeWidth: 0,
  borderRadius: 0,
  fontSize: 14,
  color: NODE_COLORS.text,
  opacity: 1,
};

const C = NODE_COLORS;

/** Hình cơ bản: nền trắng viền đen, chữ nằm giữa và tự xuống dòng. */
const SHAPE_STYLE: ShapeStyle = {
  ...BASE_STYLE,
  fill: C.background,
  stroke: C.text,
  strokeWidth: 1,
  textAlign: "center",
  wordWrap: true,
};

export const KIND_STYLE: Record<ShapeKind, ShapeStyle> = {
  frame: { ...BASE_STYLE, fill: C.background, stroke: C.border, strokeWidth: 1 },
  rect: { ...BASE_STYLE, fill: C.background, stroke: C.text, strokeWidth: 1, borderRadius: 0 },
  text: { ...BASE_STYLE, fontSize: 16 },
  button: { ...BASE_STYLE, fill: C.primary, color: C.onPrimary, borderRadius: 6 },
  input: {
    ...BASE_STYLE,
    fill: C.background,
    stroke: C.text,
    strokeWidth: 1,
    borderRadius: 6,
    color: C.textMuted,
  },
  image: { ...BASE_STYLE, fill: C.muted, stroke: C.text, strokeWidth: 1, borderRadius: 0 },
  navbar: { ...BASE_STYLE, fill: C.background, stroke: C.divider, strokeWidth: 1, color: C.text },
  ellipse: SHAPE_STYLE,
  triangle: SHAPE_STYLE,
  diamond: SHAPE_STYLE,
  hexagon: SHAPE_STYLE,
  star: SHAPE_STYLE,
  note: { ...SHAPE_STYLE, fill: C.muted },
};

/** Tạo ShapeNode hợp lệ theo schema DRA-3 (không thêm trường ngoài contract). */
/** Elip có hai cạnh bằng nhau thì gọi là Circle cho đúng hình đang thấy. */
export function shapeName(node: ShapeNode, existing: Iterable<ShapeNode>): string {
  if (node.kind !== "ellipse" || node.width !== node.height) return node.name;
  let circles = 0;
  for (const other of existing) if (other.name.startsWith("Circle ")) circles += 1;
  return `Circle ${circles + 1}`;
}

export function createNode(
  kind: ShapeKind,
  point: { x: number; y: number },
  existing: Iterable<ShapeNode>
): ShapeNode {
  let sameKind = 0;
  let maxZ = -1;
  for (const node of existing) {
    if (node.kind === kind) sameKind += 1;
    maxZ = Math.max(maxZ, node.zIndex);
  }
  const size = DEFAULT_SIZE[kind];
  return {
    id: makeId(),
    kind,
    x: Math.round(point.x),
    y: Math.round(point.y),
    width: size.width,
    height: size.height,
    rotation: 0,
    zIndex: maxZ + 1,
    style: { ...KIND_STYLE[kind] },
    locked: false,
    visible: true,
    groupId: null,
    name: `${KIND_LABEL[kind]} ${sameKind + 1}`,
    text: DEFAULT_TEXT[kind] ?? null,
    assetRef: null,
  };
}

/** Lớp nằm dưới mọi khối đang có. */
export function zIndexBelow(nodes: Iterable<ShapeNode>): number {
  let min = 1;
  for (const node of nodes) min = Math.min(min, node.zIndex);
  return min - 1;
}
