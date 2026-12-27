import type { ShapeNode } from "@drawteam/contract";

export interface Bounds {
  left: number;
  top: number;
  right: number;
  bottom: number;
}

export interface BoxBounds extends Bounds {
  width: number;
  height: number;
}

/** Hộp bao của khối, có tính góc xoay quanh góc trên-trái. */
export function nodeBounds(node: ShapeNode): Bounds {
  const angle = (node.rotation * Math.PI) / 180;
  const cos = Math.cos(angle);
  const sin = Math.sin(angle);
  const xs = [0, node.width * cos, -node.height * sin, node.width * cos - node.height * sin];
  const ys = [0, node.width * sin, node.height * cos, node.width * sin + node.height * cos];
  return {
    left: node.x + Math.min(...xs),
    top: node.y + Math.min(...ys),
    right: node.x + Math.max(...xs),
    bottom: node.y + Math.max(...ys),
  };
}

/** Hộp bao hợp nhất của tập khối, kèm width/height >= 1. Trả về fallback nếu tập rỗng. */
export function unionBounds(
  nodes: Iterable<ShapeNode>,
  fallback: BoxBounds = { left: 0, top: 0, right: 1, bottom: 1, width: 1, height: 1 }
): BoxBounds {
  let left = Infinity;
  let top = Infinity;
  let right = -Infinity;
  let bottom = -Infinity;
  for (const node of nodes) {
    const b = nodeBounds(node);
    if (b.left < left) left = b.left;
    if (b.top < top) top = b.top;
    if (b.right > right) right = b.right;
    if (b.bottom > bottom) bottom = b.bottom;
  }
  if (!Number.isFinite(left)) {
    return fallback;
  }
  return {
    left,
    top,
    right,
    bottom,
    width: Math.max(1, right - left),
    height: Math.max(1, bottom - top),
  };
}

/**
 * Khối "nằm trong" frame (FR-01): nằm trọn trong khung, zIndex cao hơn, không locked.
 * Dữ liệu phẳng (ADR-0001) nên quan hệ chứa được suy ra từ hình học, không lưu trong node.
 */
export function findContainedNodes(frame: ShapeNode, nodes: Iterable<ShapeNode>): ShapeNode[] {
  const contained: ShapeNode[] = [];
  for (const node of nodes) {
    if (node.id === frame.id || node.locked || node.zIndex <= frame.zIndex) continue;
    const bounds = nodeBounds(node);
    const inside =
      bounds.left >= frame.x &&
      bounds.top >= frame.y &&
      bounds.right <= frame.x + frame.width &&
      bounds.bottom <= frame.y + frame.height;
    if (inside) contained.push(node);
  }
  return contained;
}
