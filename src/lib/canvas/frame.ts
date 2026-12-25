import type { ShapeNode } from "@drawteam/contract";

export interface Bounds {
  left: number;
  top: number;
  right: number;
  bottom: number;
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
