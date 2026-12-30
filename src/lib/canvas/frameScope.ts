import type { ShapeNode } from "@fsd/contract";
import { buildHierarchy } from "./hierarchy";

/** Khối nằm trong frame nào: id khối → id frame. Frame và khối ở ngoài không có mặt. */
export function frameOfNodes(nodes: Iterable<ShapeNode>): Map<string, string> {
  const result = new Map<string, string>();
  for (const unit of buildHierarchy(nodes).values()) {
    let parent = unit.parent;
    while (parent && !parent.isFrame) parent = parent.parent;
    const frame = parent?.nodes.find((node) => node.kind === "frame");
    if (frame) for (const node of unit.nodes) result.set(node.id, frame.id);
  }
  return result;
}

/** Frame phải "đi vào" để giữ được vùng chọn này: mọi khối đang chọn cùng nằm trong nó. */
export function frameHolding(ids: readonly string[], frameOf: ReadonlyMap<string, string>) {
  const frame = ids.length > 0 ? frameOf.get(ids[0]) : undefined;
  return frame && ids.every((id) => frameOf.get(id) === frame) ? frame : null;
}
