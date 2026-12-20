import type { ShapeNode } from "@drawteam/contract";

/**
 * Khối "nằm trong" frame (FR-01): nằm trọn trong khung, zIndex cao hơn, không locked.
 * Dữ liệu phẳng (ADR-0001) nên quan hệ chứa được suy ra từ hình học, không lưu trong node.
 */
export function findContainedNodes(frame: ShapeNode, nodes: Iterable<ShapeNode>): ShapeNode[] {
  const contained: ShapeNode[] = [];
  for (const node of nodes) {
    if (node.id === frame.id || node.locked || node.zIndex <= frame.zIndex) continue;
    const inside =
      node.x >= frame.x &&
      node.y >= frame.y &&
      node.x + node.width <= frame.x + frame.width &&
      node.y + node.height <= frame.y + frame.height;
    if (inside) contained.push(node);
  }
  return contained;
}

/** Mở rộng danh sách id: thêm mọi khối nằm trong frame được chọn (kể cả frame lồng nhau). */
export function withFrameFollowers(
  ids: readonly string[],
  nodes: Map<string, ShapeNode>
): string[] {
  const result = new Set(ids);
  const queue = [...ids];
  while (queue.length > 0) {
    const frame = nodes.get(queue.pop() as string);
    if (frame?.kind !== "frame") continue;
    for (const child of findContainedNodes(frame, nodes.values())) {
      if (result.has(child.id)) continue;
      result.add(child.id);
      queue.push(child.id);
    }
  }
  return [...result];
}
