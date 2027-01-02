import type { ShapeNode } from "@fsd/contract";
import { buildBlockNodes } from "./blocks/build";
import { link, preset, type BlockPreset } from "./blocks/parts";
import { geometryBetween, type Point } from "./connector";
import { shapeName } from "./defaults";
import { getBlock } from "./library";
import { MAX_NODE_SIZE, MIN_NODE_SIZE } from "./tokens";

export type ToolId = "select" | "hand" | "frame" | "rect" | "ellipse" | "line" | "arrow" | "text";
export type DrawToolId = Exclude<ToolId, "select" | "hand">;

export const TOOLS: readonly { id: ToolId; label: string; key: string }[] = [
  { id: "select", label: "Chọn", key: "V" },
  { id: "hand", label: "Kéo khung nhìn", key: "H" },
  { id: "frame", label: "Khung", key: "F" },
  { id: "rect", label: "Hình chữ nhật", key: "R" },
  { id: "ellipse", label: "Hình elip", key: "O" },
  { id: "line", label: "Đường nối", key: "L" },
  { id: "arrow", label: "Mũi tên", key: "K" },
  { id: "text", label: "Văn bản", key: "T" },
];

/** Phím một chữ cái (theo vị trí phím, không phụ thuộc bộ gõ) => công cụ. */
export function toolForKey(code: string): ToolId | null {
  return TOOLS.find((tool) => code === `Key${tool.key}`)?.id ?? null;
}

export const isDrawTool = (tool: ToolId): tool is DrawToolId =>
  tool !== "select" && tool !== "hand";
export const isLineTool = (tool: ToolId) => tool === "line" || tool === "arrow";

const LINE_BLOCKS: Partial<Record<DrawToolId, BlockPreset>> = {
  line: preset("tool-line", "Đường nối", "", [link()]),
  arrow: preset("tool-arrow", "Mũi tên", "", [link({ to: { cap: "arrow" } })]),
};

const SNAP_ANGLE = Math.PI / 4;

/** Giữ Shift: hình vuông/tròn, hoặc đường theo bội số 45 độ. */
export function constrainEnd(tool: DrawToolId, start: Point, end: Point): Point {
  const dx = end.x - start.x;
  const dy = end.y - start.y;
  if (isLineTool(tool)) {
    const angle = Math.round(Math.atan2(dy, dx) / SNAP_ANGLE) * SNAP_ANGLE;
    const length = Math.hypot(dx, dy);
    return { x: start.x + Math.cos(angle) * length, y: start.y + Math.sin(angle) * length };
  }
  const side = Math.max(Math.abs(dx), Math.abs(dy));
  return { x: start.x + (dx < 0 ? -side : side), y: start.y + (dy < 0 ? -side : side) };
}

export function drawnBox(start: Point, end: Point) {
  return {
    x: Math.round(Math.min(start.x, end.x)),
    y: Math.round(Math.min(start.y, end.y)),
    width: Math.min(MAX_NODE_SIZE, Math.max(MIN_NODE_SIZE, Math.round(Math.abs(end.x - start.x)))),
    height: Math.min(MAX_NODE_SIZE, Math.max(MIN_NODE_SIZE, Math.round(Math.abs(end.y - start.y)))),
  };
}

/** Khối vẽ bằng công cụ; `end` null nghĩa là chỉ bấm, dùng kích thước mặc định. */
export function buildDrawnNode(
  tool: DrawToolId,
  start: Point,
  end: Point | null,
  existing: Iterable<ShapeNode>
): ShapeNode | null {
  const block = LINE_BLOCKS[tool] ?? getBlock(tool);
  if (!block) return null;
  const others = [...existing];
  const [node] = buildBlockNodes(block, start, others);
  if (!end) return node;
  if (isLineTool(tool)) {
    const { x, y, length, rotation } = geometryBetween(start, end);
    return { ...node, x, y, width: length, rotation };
  }
  const box = drawnBox(start, end);
  // Ô chữ không thấp hơn một dòng, kẻo chữ bị cắt mất.
  const drawn = {
    ...node,
    ...box,
    height: tool === "text" ? Math.max(node.height, box.height) : box.height,
  };
  return { ...drawn, name: shapeName(drawn, others) };
}
