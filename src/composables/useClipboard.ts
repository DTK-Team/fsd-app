import { computed, shallowRef } from "vue";
import type { ShapeNode } from "@drawteam/contract";
import { PASTE_OFFSET } from "../lib/canvas/tokens";
import { makeId } from "../lib/canvas/id";
import type { Board } from "./useBoard";
import type { Selection } from "./useSelection";

// Clipboard nội bộ (không dùng clipboard OS ở v1).
const clipboard = shallowRef<ShapeNode[]>([]);
let pasteCount = 0;
const hasClipboard = computed(() => clipboard.value.length > 0);

export function useClipboard(board: Board, selection: Selection, ensureCanEdit: () => boolean) {
  function selectedNodes(): ShapeNode[] {
    return selection.ids.value
      .map((id) => board.nodes.value.get(id))
      .filter((node): node is ShapeNode => node !== undefined)
      .sort((a, b) => a.zIndex - b.zIndex);
  }

  async function cloneNodes(source: ShapeNode[], offset: number) {
    // Can view: chặn mọi ghi dữ liệu ngay tại nguồn, không phụ thuộc nơi gọi.
    if (!ensureCanEdit()) return;
    if (source.length === 0) return;
    let nextZ = Math.max(-1, ...[...board.nodes.value.values()].map((n) => n.zIndex)) + 1;
    const groupMap = new Map<string, string>(); // nhân bản nhóm => groupId mới
    const copies = source.map((node): ShapeNode => {
      let groupId = node.groupId ?? null;
      if (groupId) {
        groupMap.set(groupId, groupMap.get(groupId) ?? makeId());
        groupId = groupMap.get(groupId) ?? null;
      }
      // TODO(DRA-4): bản sao mở khóa (đề xuất, cần xác nhận).
      return {
        ...node,
        style: { ...node.style },
        id: makeId(),
        x: node.x + offset,
        y: node.y + offset,
        zIndex: nextZ++,
        groupId,
        locked: false,
      };
    });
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
