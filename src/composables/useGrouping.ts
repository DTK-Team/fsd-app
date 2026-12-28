import { computed } from "vue";
import type { ShapeNode } from "@fsd/contract";
import { withGroupMembers } from "../lib/canvas/group";
import { groupCommands, groupOf } from "../lib/canvas/membership";
import { planGroup, planUngroup, type GroupPlan } from "../lib/canvas/userGroup";
import type { Board } from "./useBoard";
import type { Selection } from "./useSelection";

const SAVE_ERROR_MESSAGE = "Không thể lưu thay đổi. Vui lòng thử lại.";
export const HELD_MESSAGE = "Người khác đang chọn khối này.";

interface Options {
  board: Board;
  selection: Selection;
  ensureCanEdit: () => boolean;
  notify: (message: string) => void;
  /** Người khác đang chọn khối này, kể cả khi nó cũng nằm trong vùng chọn của mình. */
  isHeld: (id: string) => boolean;
}

/** Gom nhóm, tách nhóm và khóa các khối đang chọn (menu chuột phải và phím tắt). */
export function useGrouping({ board, selection, ensureCanEdit, notify, isHeld }: Options) {
  const targets = () =>
    withGroupMembers(selection.ids.value, board.nodes.value).flatMap(
      (id) => board.nodes.value.get(id) ?? []
    );

  const canGroup = computed(() => {
    const units = targets().map((node) => groupOf(node) ?? node.id);
    return new Set(units).size > 1;
  });
  const canUngroup = computed(() => targets().some((node) => groupOf(node)));
  /** true khi mọi khối đang chọn đã khóa: thao tác tiếp theo là mở khóa. */
  const isLocked = computed(() => {
    const nodes = targets();
    return nodes.length > 0 && nodes.every((node) => node.locked);
  });

  async function save(patches: Map<string, Partial<ShapeNode>>, send: () => Promise<void>) {
    const before = board.nodes.value;
    board.patchNodes(patches); // hiển thị ngay
    try {
      await send();
    } catch (err: unknown) {
      console.error("[useGrouping] lưu thất bại:", err);
      board.patchNodes(
        new Map(
          [...patches.keys()].flatMap((id) => (before.has(id) ? [[id, before.get(id)!]] : []))
        )
      );
      notify(SAVE_ERROR_MESSAGE);
    }
  }

  async function apply(plan: GroupPlan | string | null) {
    if (typeof plan === "string") return notify(plan);
    if (!plan) return;
    const patches = new Map<string, Partial<ShapeNode>>();
    const patch = (id: string, change: Partial<ShapeNode>) =>
      patches.set(id, { ...patches.get(id), ...change });
    for (const node of board.nodes.value.values()) {
      if (node.groupId && plan.ungroup.includes(node.groupId)) patch(node.id, { groupId: null });
    }
    for (const { id, groupId } of plan.memberships) patch(id, { groupId });
    for (const { id, text } of plan.texts) patch(id, { text });
    // Xét mọi khối sẽ bị ghi: tách nhóm đụng cả phần không nằm trong vùng chọn.
    if ([...patches.keys()].some(isHeld)) return notify(HELD_MESSAGE);
    await save(patches, async () => {
      for (const groupId of plan.ungroup) await board.dispatch({ type: "Ungroup", groupId });
      for (const command of groupCommands(plan.memberships)) await board.dispatch(command);
      for (const { id, text } of plan.texts) {
        await board.dispatch({ type: "UpdateProps", id, patch: { text } });
      }
    });
  }

  async function group() {
    if (!ensureCanEdit()) return;
    const newGroup = `group-${crypto.randomUUID()}`;
    await apply(planGroup(selection.ids.value, board.nodes.value, newGroup));
  }

  async function ungroup() {
    if (!ensureCanEdit()) return;
    await apply(planUngroup(selection.ids.value, board.nodes.value));
  }

  async function toggleLock() {
    if (!ensureCanEdit()) return;
    const locked = !isLocked.value;
    const nodes = targets();
    if (nodes.some((node) => isHeld(node.id))) return notify(HELD_MESSAGE);
    await save(new Map(nodes.map((node) => [node.id, { locked }])), async () => {
      for (const { id } of nodes) {
        await board.dispatch({ type: "UpdateProps", id, patch: { locked } });
      }
    });
  }

  return { canGroup, canUngroup, isLocked, group, ungroup, toggleLock };
}
