import type { ShapeNode, ShapeStyle } from "@fsd/contract";
import { isConnector } from "./connector";
import { nodeBounds, type Bounds } from "./frame";

function sameStyle(a: ShapeStyle, b: ShapeStyle): boolean {
  if (a === b) return true;
  const aKeys = Object.keys(a) as (keyof ShapeStyle)[];
  const bKeys = Object.keys(b) as (keyof ShapeStyle)[];
  if (aKeys.length !== bKeys.length) return false;
  for (let i = 0; i < aKeys.length; i += 1) {
    const key = aKeys[i];
    if (a[key] !== b[key]) return false;
  }
  return true;
}

/** Zero-allocation structural equality check for `ShapeNode` (avoids `JSON.stringify`). */
export function sameShapeNode(a: ShapeNode, b: ShapeNode): boolean {
  if (a === b) return true;
  return (
    a.id === b.id &&
    a.kind === b.kind &&
    a.x === b.x &&
    a.y === b.y &&
    a.width === b.width &&
    a.height === b.height &&
    a.rotation === b.rotation &&
    a.zIndex === b.zIndex &&
    a.locked === b.locked &&
    a.visible === b.visible &&
    a.groupId === b.groupId &&
    a.name === b.name &&
    a.text === b.text &&
    a.assetRef === b.assetRef &&
    sameStyle(a.style, b.style)
  );
}

/** Khối chiếm ít hơn chừng này px² trên màn hình (cỡ ô 6×6) coi như không nhìn thấy. */
export const MIN_DRAWN_AREA_PX2 = 36;
/** Đường kẻ và dây nối gần như không có bề dày nên đo theo chiều dài (px trên màn hình). */
export const MIN_DRAWN_LINE_PX = 6;
/** Cạnh ngắn từ mức này trở xuống (đơn vị bản vẽ) thì coi là đường kẻ. */
const LINE_THICKNESS = 4;
/** Chữ cao dưới mức này (px) chỉ còn là vệt mờ, dù khung chữ còn rộng. */
export const MIN_DRAWN_TEXT_PX = 3;

/** Dưới mức zoom này nhãn frame (chữ 12px) và chi tiết vỏ máy chỉ còn là vệt mờ. */
export const DETAIL_MIN_SCALE = MIN_DRAWN_TEXT_PX / 12;

export function isTooSmall(node: ShapeNode, bounds: Bounds, scale: number): boolean {
  if (node.kind === "text" && node.style.fontSize * scale < MIN_DRAWN_TEXT_PX) return true;
  const width = (bounds.right - bounds.left) * scale;
  const height = (bounds.bottom - bounds.top) * scale;
  if (isConnector(node) || Math.min(node.width, node.height) <= LINE_THICKNESS) {
    return Math.max(width, height) < MIN_DRAWN_LINE_PX;
  }
  return width * height < MIN_DRAWN_AREA_PX2;
}

export function boundsIntersect(a: Bounds, b: Bounds): boolean {
  return a.left <= b.right && a.right >= b.left && a.top <= b.bottom && a.bottom >= b.top;
}

/** Khối chạm hộp quét chọn. Tính trên dữ liệu nên gồm cả khối đang không được vẽ. */
export function nodesInBox(
  nodes: readonly ShapeNode[],
  box: Bounds,
  connectorBounds?: ReadonlyMap<string, Bounds>
): string[] {
  return nodes
    .filter(
      (node) =>
        node.visible && boundsIntersect(connectorBounds?.get(node.id) ?? nodeBounds(node), box)
    )
    .map((node) => node.id);
}

export interface ViewportCullInput {
  sorted: ShapeNode[];
  viewportWidth: number;
  viewportHeight: number;
  scale: number;
  offsetX: number;
  offsetY: number;
  alwaysIncludeIds?: ReadonlySet<string>;
  /** Vùng đang chọn: còn một khối trong camera thì giữ cả cụm, kể cả khối quá nhỏ. */
  selectedIds?: ReadonlySet<string>;
  parentOf?: ReadonlyMap<string, string>;
  connectorBounds?: ReadonlyMap<string, Bounds>;
}

/**
 * Filters `sorted` to nodes visible in the current viewport (plus selected, editing,
 * parent frames needed for clipping, and intersecting connectors).
 * Bỏ cả khối quá nhỏ để thấy được ở mức zoom hiện tại, trừ frame.
 * Preserves original `zIndex` sort order. Chỉ bỏ vẽ trên máy này, không đổi dữ liệu.
 */
export function filterVisibleNodes(input: ViewportCullInput): ShapeNode[] {
  const {
    sorted,
    viewportWidth,
    viewportHeight,
    scale,
    offsetX,
    offsetY,
    alwaysIncludeIds,
    selectedIds,
    parentOf,
    connectorBounds,
  } = input;

  // Chưa đo được khung nhìn thì vẽ hết.
  if (viewportWidth <= 0 || viewportHeight <= 0 || scale <= 0) {
    return sorted;
  }

  // Khung camera đúng bằng stage: khối nào không chạm vào thì không vẽ.
  const viewBounds: Bounds = {
    left: -offsetX / scale,
    top: -offsetY / scale,
    right: (viewportWidth - offsetX) / scale,
    bottom: (viewportHeight - offsetY) / scale,
  };

  const boundsOf = (node: ShapeNode) => connectorBounds?.get(node.id) ?? nodeBounds(node);
  const isSelectionInView =
    selectedIds !== undefined &&
    selectedIds.size > 0 &&
    sorted.some((node) => selectedIds.has(node.id) && boundsIntersect(boundsOf(node), viewBounds));

  const keepIds = new Set<string>();
  for (let i = 0; i < sorted.length; i += 1) {
    const node = sorted[i];
    if (alwaysIncludeIds?.has(node.id) || (isSelectionInView && selectedIds.has(node.id))) {
      keepIds.add(node.id);
      continue;
    }
    const bounds = boundsOf(node);
    if (
      (node.kind === "frame" || !isTooSmall(node, bounds, scale)) &&
      boundsIntersect(bounds, viewBounds)
    ) {
      keepIds.add(node.id);
    }
  }

  // Ensure ancestor frames of any visible node stay mounted so clip functions & grouping stay accurate.
  if (parentOf && parentOf.size > 0) {
    const snapshot = [...keepIds];
    for (let i = 0; i < snapshot.length; i += 1) {
      let current = parentOf.get(snapshot[i]);
      let guard = 0;
      while (current && !keepIds.has(current) && guard < 16) {
        keepIds.add(current);
        current = parentOf.get(current);
        guard += 1;
      }
    }
  }

  if (keepIds.size === sorted.length) {
    return sorted;
  }
  return sorted.filter((node) => keepIds.has(node.id));
}
