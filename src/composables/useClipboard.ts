import { computed, shallowRef } from "vue";
import type { ShapeNode } from "@drawteam/contract";
import { PASTE_OFFSET } from "../lib/canvas/tokens";
import { remapConnector } from "../lib/canvas/connector";
import {
  freedomOf,
  groupOf,
  membershipOf,
  parentRefOf,
  refOf,
  withGroup,
} from "../lib/canvas/membership";
import { makeId } from "../lib/canvas/id";
import type { Board } from "./useBoard";
import type { Selection } from "./useSelection";

// Clipboard nội bộ (không dùng clipboard OS ở v1).
const clipboard = shallowRef<ShapeNode[]>([]);
let pasteCount = 0;
const hasClipboard = computed(() => clipboard.value.length > 0);

export function useClipboard(board: Board, selection: Selection, ensureCanEdit: () => boolean) {
  function selectedNodes(): ShapeNode[] {
    const nodes = selection.ids.value
      .map((id) => board.nodes.value.get(id))
      .filter((node): node is ShapeNode => node !== undefined)
      .sort((a, b) => a.zIndex - b.zIndex);
    // Chép riêng phần đã mở khóa: bản sao là khối đơn nằm trong component, không phải component mới.
    const attached = new Set(nodes.filter((node) => !freedomOf(node)).map(groupOf));
    const isWhole = (group: string) =>
      attached.has(group) ||
      [...board.nodes.value.values()].every(
        (node) => groupOf(node) !== group || nodes.includes(node)
      );
    return nodes.map((node) => {
      const group = groupOf(node);
      if (!group || isWhole(group)) return node;
      const parent = freedomOf(node) === "loose" ? parentRefOf(node) : group;
      return { ...node, groupId: parent === undefined ? null : membershipOf(node.id, parent) };
    });
  }

  async function cloneNodes(source: ShapeNode[], offset: number) {
    // Can view: chặn mọi ghi dữ liệu ngay tại nguồn, không phụ thuộc nơi gọi.
    if (!ensureCanEdit()) return;
    if (source.length === 0) return;
    let nextZ = Math.max(-1, ...[...board.nodes.value.values()].map((n) => n.zIndex)) + 1;
    // Nhân bản => id và groupId mới; dây nối trỏ sang bản sao tương ứng.
    const refs = new Map<string, string>();
    for (const node of source) {
      refs.set(node.id, makeId());
      const group = groupOf(node);
      if (group && !refs.has(group)) refs.set(group, makeId());
    }
    const existing = new Set([...board.nodes.value.values()].map(refOf));
    /** Bản sao nằm trong bản sao của khối cha; cha không được chép theo thì giữ cha cũ nếu còn. */
    function copyMembership(node: ShapeNode): string | null {
      const group = groupOf(node);
      const ref = refs.get(group ?? node.id) ?? makeId();
      const parent = parentRefOf(node);
      const isKept = parent !== undefined && (parent === "" || existing.has(parent));
      const nextParent = (parent && refs.get(parent)) ?? (isKept ? parent : undefined);
      if (group) return withGroup(node, ref, nextParent);
      return nextParent === undefined ? null : membershipOf(ref, nextParent);
    }
    // TODO(DRA-4): bản sao mở khóa (đề xuất, cần xác nhận).
    const copies = source.map((node): ShapeNode => ({
      ...node,
      style: { ...node.style },
      id: refs.get(node.id) ?? makeId(),
      x: node.x + offset,
      y: node.y + offset,
      zIndex: nextZ++,
      groupId: copyMembership(node),
      locked: false,
      text: remapConnector(node.text, refs),
    }));
    // TODO(DRA-4): contract chưa có lệnh batch; mỗi bản sao là một CreateShape.
    for (const node of copies) await board.dispatch({ type: "CreateShape", node });
    selection.select(copies.map((node) => node.id));
  }

  const copy = () => {
    const nodes = selectedNodes();
    if (nodes.length === 0) return;
    clipboard.value = nodes;
    pasteCount = 0;
  };

  const paste = async () => {
    // Không tăng pasteCount khi không có gì để dán hoặc chỉ được xem, kẻo lần dán thật bị lệch toạ độ.
    if (clipboard.value.length === 0 || !ensureCanEdit()) return;
    pasteCount += 1;
    await cloneNodes(clipboard.value, PASTE_OFFSET * pasteCount);
  };

  const duplicate = () => cloneNodes(selectedNodes(), PASTE_OFFSET);

  return { copy, paste, duplicate, hasClipboard };
}
