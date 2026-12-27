import type { ShapeNode, ShapeStyle } from "@fsd/contract";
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

/** Minimum node count before viewport culling activates (keeps small boards zero-overhead). */
export const VIEWPORT_CULL_THRESHOLD = 80;

/** Screen-space overscan margin (px) around the visible stage so fast panning never flashes. */
export const VIEWPORT_CULL_MARGIN_PX = 320;

export function boundsIntersect(a: Bounds, b: Bounds): boolean {
  return a.left <= b.right && a.right >= b.left && a.top <= b.bottom && a.bottom >= b.top;
}

export interface ViewportCullInput {
  sorted: ShapeNode[];
  viewportWidth: number;
  viewportHeight: number;
  scale: number;
  offsetX: number;
  offsetY: number;
  alwaysIncludeIds?: ReadonlySet<string>;
  parentOf?: ReadonlyMap<string, string>;
  connectorBounds?: ReadonlyMap<string, Bounds>;
}

/**
 * Filters `sorted` to nodes visible in the current viewport (plus selected, editing,
 * parent frames needed for clipping, and intersecting connectors) when board size reaches
 * `VIEWPORT_CULL_THRESHOLD`. Preserves original `zIndex` sort order.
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
    parentOf,
    connectorBounds,
  } = input;

  if (
    sorted.length < VIEWPORT_CULL_THRESHOLD ||
    viewportWidth <= 0 ||
    viewportHeight <= 0 ||
    scale <= 0
  ) {
    return sorted;
  }

  const marginWorld = VIEWPORT_CULL_MARGIN_PX / scale;
  const viewBounds: Bounds = {
    left: -offsetX / scale - marginWorld,
    top: -offsetY / scale - marginWorld,
    right: (viewportWidth - offsetX) / scale + marginWorld,
    bottom: (viewportHeight - offsetY) / scale + marginWorld,
  };

  const keepIds = new Set<string>();
  for (let i = 0; i < sorted.length; i += 1) {
    const node = sorted[i];
    if (alwaysIncludeIds?.has(node.id)) {
      keepIds.add(node.id);
      continue;
    }
    const bounds = connectorBounds?.get(node.id) ?? nodeBounds(node);
    if (boundsIntersect(bounds, viewBounds)) {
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
