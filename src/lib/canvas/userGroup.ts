import type { ShapeNode } from "@fsd/contract";
import { isConnector, readConnector, writeConnector } from "./connector";
import { buildHierarchy, unitOf } from "./hierarchy";
import { bodyOf, groupOf, membershipOf, parentRefOf, refOf, withParent } from "./membership";

export const GROUP_LOCKED_MESSAGE = "Mở khóa khối trước khi gom hoặc tách nhóm.";
export const GROUP_FRAME_MESSAGE = "Frame không thể nằm trong nhóm.";

export interface GroupPlan {
  /** Nhóm cũ cần bỏ trước (lệnh Ungroup khớp nguyên chuỗi `groupId`). */
  ungroup: string[];
  memberships: { id: string; groupId: string }[];
  /** Dây đang bám vào nhóm sắp mất: chuyển sang bám vào khối nền của nhóm đó. */
  texts: { id: string; text: string }[];
}

type Nodes = ReadonlyMap<string, ShapeNode>;

/** Mọi phần (kể cả phần đã mở khóa) của các nhóm có mặt trong `ids`, cùng các khối đơn đã chọn. */
function wholeSelection(ids: readonly string[], nodes: Nodes): ShapeNode[] {
  const selected = ids.flatMap((id) => nodes.get(id) ?? []);
  const groups = new Set(selected.map(groupOf).filter(Boolean));
  const result = new Set(selected);
  for (const node of nodes.values()) if (groups.has(groupOf(node))) result.add(node);
  return [...result];
}

function partsByRef(nodes: readonly ShapeNode[]) {
  const groups = new Map<string, ShapeNode[]>();
  for (const node of nodes) {
    const group = groupOf(node);
    if (group) groups.set(group, [...(groups.get(group) ?? []), node]);
  }
  return groups;
}

function retargetWires(nodes: Nodes, gone: ReadonlyMap<string, ShapeNode[]>) {
  return [...nodes.values()].filter(isConnector).flatMap((node) => {
    const connector = readConnector(node);
    let changed = false;
    for (const side of ["from", "to"] as const) {
      const parts = gone.get(connector[side].ref ?? "");
      if (!parts) continue;
      connector[side] = { ...connector[side], ref: bodyOf(parts).id };
      changed = true;
    }
    return changed ? [{ id: node.id, text: writeConnector(connector) }] : [];
  });
}

/** Gom các khối đang chọn thành một nhóm phẳng; null nếu không có gì để gom. */
export function planGroup(
  ids: readonly string[],
  nodes: Nodes,
  newGroup: string
): GroupPlan | string | null {
  const members = wholeSelection(ids, nodes);
  const refs = new Set(members.map(refOf));
  if (refs.size < 2) return null;
  if (members.some((node) => node.kind === "frame")) return GROUP_FRAME_MESSAGE;
  if (members.some((node) => node.locked)) return GROUP_LOCKED_MESSAGE;

  // Cả nhóm cùng nằm trong một khối cha thì ghi khối cha đó, khác nhau thì để suy theo vị trí.
  const hierarchy = buildHierarchy(nodes.values());
  const parents = new Set(
    members.flatMap((node) => {
      const parent = unitOf(node, hierarchy)?.parent?.ref;
      return parent && (refs.has(parent) || members.some((m) => m.id === parent)) ? [] : [parent];
    })
  );
  const [parent] = parents;
  const groupId =
    parents.size === 1 && parent !== undefined ? membershipOf(newGroup, parent) : newGroup;

  const inside = new Set(members.map((node) => node.id));
  const gone = partsByRef(members);
  const followers = [...nodes.values()].filter(
    (node) => !inside.has(node.id) && gone.has(parentRefOf(node) ?? "")
  );
  return {
    ungroup: [],
    memberships: [
      ...members.map((node) => ({ id: node.id, groupId })),
      ...followers.map((node) => ({ id: node.id, groupId: withParent(node, newGroup) })),
    ],
    texts: retargetWires(nodes, gone),
  };
}

/** Tách mọi nhóm đang chọn thành các khối độc lập; null nếu không chọn nhóm nào. */
export function planUngroup(ids: readonly string[], nodes: Nodes): GroupPlan | string | null {
  const members = wholeSelection(ids, nodes).filter((node) => groupOf(node));
  if (members.length === 0) return null;
  if (members.some((node) => node.locked)) return GROUP_LOCKED_MESSAGE;

  const gone = partsByRef(members);
  const inside = new Set(members.map((node) => node.id));
  const kept = members.flatMap((node) => {
    const parent = parentRefOf(node);
    return parent === undefined ? [] : [{ id: node.id, groupId: membershipOf(node.id, parent) }];
  });
  const followers = [...nodes.values()].flatMap((node) => {
    const parts = gone.get(parentRefOf(node) ?? "");
    return parts && !inside.has(node.id)
      ? [{ id: node.id, groupId: withParent(node, bodyOf(parts).id) }]
      : [];
  });
  return {
    ungroup: [...new Set(members.map((node) => node.groupId!))],
    memberships: [...kept, ...followers],
    texts: retargetWires(nodes, gone),
  };
}
