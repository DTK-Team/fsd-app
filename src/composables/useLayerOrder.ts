import { computeReorder, type ZOrderOp } from "../lib/canvas/zorder";
import type { Board } from "./useBoard";
import type { Selection } from "./useSelection";
import { buildHierarchy, unitOf } from "../lib/canvas/hierarchy";

export function useLayerOrder(board: Board, selection: Selection, ensureCanEdit: () => boolean) {
  async function reorder(op: ZOrderOp) {
    if (!ensureCanEdit()) return;
    const ids = selection.ids.value.filter((id) => board.nodes.value.get(id)?.locked === false);
    if (ids.length === 0) return;
    const hierarchy = buildHierarchy(board.nodes.value.values());
    const holdersOf = (id: string) => {
      const node = board.nodes.value.get(id);
      const holders: string[] = [];
      let unit = node && unitOf(node, hierarchy)?.parent;
      for (; unit; unit = unit.parent) holders.push(...unit.nodes.map((part) => part.id));
      return holders;
    };
    const changes = computeReorder(board.sorted.value, ids, op, holdersOf);
    if (changes.length === 0) return;
    board.patchZIndex(changes); // hiển thị ngay
    // ReorderLayer chỉ nhận 1 node nên đổi chỗ nhiều khối = nhiều lệnh.
    for (const change of changes) await board.dispatch({ type: "ReorderLayer", ...change });
  }
  return { reorder };
}
