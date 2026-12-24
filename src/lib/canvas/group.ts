import type { ShapeNode } from "@drawteam/contract";

/** Mở rộng danh sách id: thêm mọi khối cùng groupId. */
export function withGroupMembers(ids: readonly string[], nodes: Map<string, ShapeNode>): string[] {
  const groups = new Set<string>();
  for (const id of ids) {
    const groupId = nodes.get(id)?.groupId;
    if (groupId) groups.add(groupId);
  }
  if (groups.size === 0) return [...ids];
  const members = [...nodes.values()]
    .filter((node) => node.groupId && groups.has(node.groupId))
    .map((node) => node.id);
  return [...new Set([...ids, ...members])];
}

/** Các cụm có từ hai khối trở lên đang được chọn: vẽ một khung chung thay vì từng khung. */
export function selectedGroups(ids: readonly string[], nodes: Map<string, ShapeNode>): string[][] {
  const groups = new Map<string, string[]>();
  for (const id of ids) {
    const groupId = nodes.get(id)?.groupId;
    if (groupId) groups.set(groupId, [...(groups.get(groupId) ?? []), id]);
  }
  return [...groups.values()].filter((members) => members.length > 1);
}
