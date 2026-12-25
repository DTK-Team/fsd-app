import type { ShapeNode } from "@drawteam/contract";
import { bodyOf, freedomOf, groupOf } from "./membership";

function partsByGroup(nodes: Iterable<ShapeNode>): Map<string, ShapeNode[]> {
  const groups = new Map<string, ShapeNode[]>();
  for (const node of nodes) {
    const group = groupOf(node);
    if (group) groups.set(group, [...(groups.get(group) ?? []), node]);
  }
  return groups;
}

/**
 * Mở rộng danh sách id: thêm mọi phần của cùng component ghép. Phần đã mở khóa thì đứng riêng, trừ
 * phần nền: kéo nền là kéo cả component.
 */
export function withGroupMembers(ids: readonly string[], nodes: Map<string, ShapeNode>): string[] {
  const groups = partsByGroup(nodes.values());
  const result = new Set(ids);
  for (const id of ids) {
    const node = nodes.get(id);
    const parts = node && groups.get(groupOf(node) ?? "");
    if (!node || !parts || (freedomOf(node) && bodyOf(parts) !== node)) continue;
    for (const part of parts) result.add(part.id);
  }
  return [...result];
}

/** Các component được chọn (kể cả khi chỉ chọn một phần đang khóa của nó), để vẽ khung chung. */
export function selectedGroups(ids: readonly string[], nodes: Map<string, ShapeNode>): string[][] {
  const selected = new Set(withGroupMembers(ids, nodes));
  return [...partsByGroup(nodes.values()).values()]
    .filter((parts) => parts.length > 1 && parts.every((part) => selected.has(part.id)))
    .map((parts) => parts.map((part) => part.id));
}
