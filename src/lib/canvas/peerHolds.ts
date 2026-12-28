import type { ShapeNode } from "@fsd/contract";
import { withGroupMembers } from "./group";

export interface PeerHold {
  name: string;
  color: string;
}

/** Người khác chọn một phần của cụm thì giữ cả cụm. Ai chọn trước trong danh sách giữ khối đó. */
export function heldNodes(
  holds: readonly (PeerHold & { ids: readonly string[] })[],
  nodes: Map<string, ShapeNode>
): Map<string, PeerHold> {
  const held = new Map<string, PeerHold>();
  for (const { ids, name, color } of holds) {
    const known = ids.filter((id) => nodes.has(id));
    for (const id of withGroupMembers(known, nodes)) {
      if (!held.has(id)) held.set(id, { name, color });
    }
  }
  return held;
}
