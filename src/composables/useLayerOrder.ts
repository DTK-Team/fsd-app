import { computeReorder, type ZOrderOp } from "../lib/canvas/zorder";
import type { Board } from "./useBoard";
import type { Selection } from "./useSelection";

export function useLayerOrder(board: Board, selection: Selection, ensureCanEdit: () => boolean) {
  async function reorder(op: ZOrderOp) {
    if (!ensureCanEdit()) return;
    const ids = selection.ids.value.filter((id) => board.nodes.value.get(id)?.locked === false);
    if (ids.length === 0) return;
    const changes = computeReorder(board.sorted.value, ids, op);
    if (changes.length === 0) return;
    board.patchZIndex(changes); // hiển thị ngay
    // ReorderLayer chỉ nhận 1 node nên đổi chỗ nhiều khối = nhiều lệnh.
    for (const change of changes) await board.dispatch({ type: "ReorderLayer", ...change });
  }
  return { reorder };
}
