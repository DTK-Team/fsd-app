import { computed } from "vue";
import type { ShapeNode, ShapeTransform } from "@fsd/contract";
import { withGroupMembers } from "../lib/canvas/group";
import { planLayerMove, type LayerMove } from "../lib/canvas/layerMove";
import { buildLayerTree } from "../lib/canvas/layers";
import { canEditText } from "../lib/canvas/textEdit";
import { isConnector } from "../lib/canvas/connector";
import { boundsOf, contains } from "../lib/canvas/hierarchy";
import { bodyOf, freedomOf, groupCommands, groupOf, withFreedom } from "../lib/canvas/membership";
import { MAX_FRAME_NAME_LENGTH } from "../lib/inspector/propertyUtils";
import type { Board } from "./useBoard";
import type { Connectors } from "./useConnectors";
import type { Selection } from "./useSelection";

const COMPONENT_LOCKED_MESSAGE = "Component đang bị khóa. Mở khóa component trước.";
const LOCK_ERROR_MESSAGE = "Không thể đổi trạng thái khóa. Vui lòng thử lại.";
const HELD_MESSAGE = "Người khác đang chọn khối này.";
const RENAME_ERROR_MESSAGE = "Không thể đổi tên Frame. Vui lòng thử lại.";
const SAVE_ERROR_MESSAGE = "Không thể di chuyển lớp. Vui lòng thử lại.";

interface Options {
  board: Board;
  selection: Selection;
  connectors: Connectors;
  ensureCanEdit: () => boolean;
  notify: (message: string) => void;
  /** Khối người khác đang chọn. */
  isHeld: (id: string) => boolean;
}

/** Dữ liệu và hành động cho bảng Layers. */
export function useLayers({
  board,
  selection,
  connectors,
  ensureCanEdit,
  notify,
  isHeld,
}: Options) {
  const layers = computed(() => buildLayerTree(board.nodes.value.values()));

  /** Theo cùng luật chọn với canvas: component ghép không tách rời, trừ phần chữ và phần đã mở khóa. */
  function selectLayer(ids: string[], additive: boolean) {
    const node = ids.length === 1 ? board.nodes.value.get(ids[0]) : undefined;
    const target =
      node && groupOf(node) && !canEditText(node) && !freedomOf(node)
        ? withGroupMembers(ids, board.nodes.value)
        : ids;
    if (!additive) return selection.select(target);
    const others = selection.ids.value.filter((id) => !target.includes(id));
    selection.select(target.every(selection.has) ? others : [...others, ...target]);
  }

  /** Mọi phần của component mà khối này thuộc về; rỗng nếu là khối đơn. */
  function partsOf(id: string): ShapeNode[] {
    const nodes = board.nodes.value;
    const node = nodes.get(id);
    const group = node && groupOf(node);
    return group ? [...nodes.values()].filter((other) => groupOf(other) === group) : [];
  }

  /** Khóa một phần liền với component, hoặc mở khóa để chỉnh riêng phần đó. */
  async function setPartLocked(id: string, parts: ShapeNode[], locked: boolean) {
    const node = parts.find((part) => part.id === id);
    if (!node) return;
    if (node.locked) return notify(COMPONENT_LOCKED_MESSAGE);
    const body = bodyOf(parts);
    const isOnBody = node === body || contains(boundsOf([body]), boundsOf([node]));
    const groupId = withFreedom(node, locked ? undefined : isOnBody ? "free" : "loose");
    board.patchNodes(new Map([[id, { groupId }]])); // hiển thị ngay
    if (!locked) selection.select([id]); // hiện khung để chỉnh luôn
    try {
      await board.dispatch({ type: "Group", ids: [id], groupId });
    } catch {
      board.patchNodes(new Map([[id, { groupId: node.groupId }]]));
      notify(LOCK_ERROR_MESSAGE);
    }
  }

  async function setLayerFlags(ids: string[], flags: { locked?: boolean; visible?: boolean }) {
    if (!ensureCanEdit()) return;
    if (ids.some(isHeld)) return notify(HELD_MESSAGE);
    const parts = ids.length === 1 ? partsOf(ids[0]) : [];
    if (flags.locked !== undefined && parts.length > 1) {
      return setPartLocked(ids[0], parts, flags.locked);
    }
    board.patchNodes(new Map(ids.map((id) => [id, flags]))); // hiển thị ngay
    // Contract chưa có lệnh cho nhiều khối: mỗi khối một UpdateProps.
    for (const id of ids) await board.dispatch({ type: "UpdateProps", id, patch: flags });
  }

  async function moveLayer(move: LayerMove) {
    if (!ensureCanEdit()) return;
    const before = board.nodes.value;
    const plan = planLayerMove([...before.values()], layers.value, move);
    if (typeof plan === "string") return notify(plan);
    if (!plan) return;
    if (plan.nodeIds.some(isHeld)) return notify(HELD_MESSAGE);
    const { nodeIds, shift, memberships, zChanges } = plan;

    const patches = new Map<string, Partial<ShapeNode>>();
    const patch = (id: string, change: Partial<ShapeNode>) =>
      patches.set(id, { ...patches.get(id), ...change });
    for (const { id, zIndex } of zChanges) patch(id, { zIndex });
    for (const { id, groupId } of memberships) patch(id, { groupId });

    let transforms: ShapeTransform[] = [];
    if (shift) {
      transforms = [...shift.ids].flatMap((id) => {
        const node = before.get(id);
        if (!node || isConnector(node)) return []; // dây đi theo khối, tính ở followTransforms
        const { x, y, width, height, rotation } = node;
        return [{ id, x: x + shift.dx, y: y + shift.dy, width, height, rotation }];
      });
      transforms.push(...connectors.followTransforms(transforms, shift));
      for (const { id, ...placement } of transforms) patch(id, placement);
    }
    board.patchNodes(patches); // hiển thị ngay, rồi mới gửi từng lệnh

    try {
      if (transforms.length > 0) await board.dispatch({ type: "CommitTransform", transforms });
      for (const command of groupCommands(memberships)) await board.dispatch(command);
      for (const change of zChanges) await board.dispatch({ type: "ReorderLayer", ...change });
    } catch {
      board.patchNodes(
        new Map(
          [...patches.keys()].flatMap((id) => {
            const node = before.get(id);
            return node ? [[id, node] as const] : [];
          })
        )
      );
      notify(SAVE_ERROR_MESSAGE);
      return;
    }
    selectLayer(nodeIds, false);
  }

  async function renameLayer(nodeId: string, rawName: string) {
    if (!ensureCanEdit()) return;
    const target = board.nodes.value.get(nodeId);
    if (!target || target.locked) return;
    if (isHeld?.(nodeId)) return notify(HELD_MESSAGE);
    const trimmed = rawName.trim().slice(0, MAX_FRAME_NAME_LENGTH);
    if (!trimmed || trimmed === target.name) return;
    board.patchNodes(new Map([[nodeId, { name: trimmed }]]));
    try {
      await board.dispatch({ type: "UpdateProps", id: nodeId, patch: { name: trimmed } });
    } catch {
      board.patchNodes(new Map([[nodeId, { name: target.name }]]));
      notify(RENAME_ERROR_MESSAGE);
    }
  }

  return { layers, selectLayer, setLayerFlags, moveLayer, renameLayer };
}
