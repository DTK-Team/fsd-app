import type Konva from "konva";
import type { ShapeTransform } from "@drawteam/contract";
import {
  buildHierarchy,
  dragLimits,
  frameAround,
  unitOf,
  withFollowers,
  type DragLimits,
  type Unit,
} from "../lib/canvas/hierarchy";
import { groupCommands, withParent } from "../lib/canvas/membership";
import { withGroupMembers } from "../lib/canvas/group";
import { MIN_NODE_SIZE } from "../lib/canvas/tokens";
import { isConnector } from "../lib/canvas/connector";
import type { Board } from "./useBoard";
import type { Connectors } from "./useConnectors";
import type { Selection } from "./useSelection";

interface Options {
  board: Board;
  selection: Selection;
  connectors: Connectors;
  getStage: () => Konva.Stage | null;
  nodeById: (id: string) => Konva.Node | undefined;
  ensureCanEdit: () => boolean;
  notify: (message: string) => void;
}

interface DragSession {
  targetId: string;
  positions: Map<string, { x: number; y: number }>;
  /** Các khối được kéo mà khối cha không đi theo. */
  roots: Unit[];
  limits: DragLimits;
}

const COMMIT_ERROR_MESSAGE = "Không thể lưu thay đổi. Vui lòng thử lại.";

/** Khối vốn mảnh hơn mức tối thiểu (đường kẻ) giữ nguyên bề dày khi resize chiều còn lại. */
const resized = (size: number, scale: number) =>
  Math.max(Math.min(MIN_NODE_SIZE, size), size * scale);

/**
 * Kéo/resize chạy 60fps trên node Konva (Optimistic UI); chỉ gửi lệnh ở dragend/transformend,
 * gom MỌI khối liên quan vào MỘT CommitTransform.
 */
export function useNodeTransform({
  board,
  selection,
  connectors,
  getStage,
  nodeById,
  ensureCanEdit,
  notify,
}: Options) {
  let session: DragSession | null = null;
  let dragged = false;

  function writableSelectedIds(): string[] {
    return selection.ids.value.filter((id) => board.nodes.value.get(id)?.locked === false);
  }

  function restore(positions: Map<string, { x: number; y: number }>) {
    for (const [id, pos] of positions) nodeById(id)?.position(pos);
    getStage()?.batchDraw();
  }

  /** Đưa node về dữ liệu thật trong state (khi lệnh lỗi). */
  function revert(ids: string[]) {
    for (const id of ids) {
      const data = board.nodes.value.get(id);
      const node = nodeById(id);
      if (!data || !node) continue;
      node.position({ x: data.x, y: data.y });
      node.scale({ x: 1, y: 1 });
    }
    getStage()?.batchDraw();
  }

  /** true nếu lệnh đã được gửi và backend chấp nhận; false nếu bị chặn hoặc lỗi. */
  async function commit(transforms: ShapeTransform[]): Promise<boolean> {
    // Hàng rào cuối: không bao giờ commit khối locked hoặc khi chỉ xem.
    const writable = transforms.filter((t) => board.nodes.value.get(t.id)?.locked === false);
    if (writable.length === 0 || !ensureCanEdit()) return false;
    const before = new Map(
      writable.flatMap(({ id }) => {
        const node = board.nodes.value.get(id);
        return node ? [[id, node] as const] : [];
      })
    );
    // Cập nhật màn hình trước, để dây nối không giật về chỗ cũ trong lúc chờ backend.
    board.patchNodes(new Map(writable.map(({ id, ...placement }) => [id, placement])));
    try {
      await board.dispatch({ type: "CommitTransform", transforms: writable });
      return true;
    } catch {
      board.patchNodes(before);
      revert(writable.map((t) => t.id));
      notify(COMMIT_ERROR_MESSAGE);
      return false;
    }
  }

  function onDragStart(e: Konva.KonvaEventObject<DragEvent>) {
    if (e.target === getStage()) return;
    dragged = true;
    const ids = withFollowers(
      withGroupMembers([...new Set([e.target.id(), ...writableSelectedIds()])], board.nodes.value),
      board.nodes.value
    );
    const positions = new Map<string, { x: number; y: number }>();
    for (const id of ids) {
      // Dây nối tự tính theo khối; chỉ dây đang được kéo trực tiếp mới do Konva dời.
      if (id !== e.target.id() && isConnector(board.nodes.value.get(id))) continue;
      const node = nodeById(id);
      if (node) positions.set(id, { x: node.x(), y: node.y() });
    }
    const movingIds = new Set(ids);
    const isMoving = (unit: Unit) => movingIds.has(unit.nodes[0].id);
    const roots = [...buildHierarchy(board.nodes.value.values()).values()].filter(
      (unit) => !unit.isConnector && isMoving(unit) && !(unit.parent && isMoving(unit.parent))
    );
    session = { targetId: e.target.id(), positions, roots, limits: dragLimits(roots) };
    connectors.shift.value = { ids: new Set(ids), dx: 0, dy: 0 };
  }

  function onDragMove(e: Konva.KonvaEventObject<DragEvent>) {
    const start = session?.positions.get(e.target.id());
    if (!session || !start) return;
    const { minX, maxX, minY, maxY } = session.limits;
    const dx = Math.min(maxX, Math.max(minX, e.target.x() - start.x));
    const dy = Math.min(maxY, Math.max(minY, e.target.y() - start.y));
    e.target.position({ x: start.x + dx, y: start.y + dy }); // chạm mép khối cha thì dừng lại
    if (connectors.shift.value) connectors.shift.value = { ...connectors.shift.value, dx, dy };
    for (const [id, pos] of session.positions) {
      if (id !== e.target.id()) nodeById(id)?.position({ x: pos.x + dx, y: pos.y + dy });
    }
  }

  async function onDragEnd(e: Konva.KonvaEventObject<DragEvent>) {
    if (e.target === getStage() || !session) return;
    const { roots } = session;
    const ids = [...session.positions.keys()];
    const shift = connectors.shift.value;
    session = null;
    const moved = collectTransforms(
      ids.filter((id) => !isConnector(board.nodes.value.get(id))),
      false
    );
    const followed = connectors.followTransforms(moved, shift);
    connectors.shift.value = null;
    // Khối đang thuộc Frame theo vị trí: ghi hẳn Frame làm cha, để kéo quá mép cũng không thoát ra.
    const stayed = storeParents(
      roots.flatMap((unit) =>
        unit.parent && !unit.isParentStored ? [{ unit, parent: unit.parent }] : []
      )
    );
    if (!(await commit([...moved, ...followed]))) return stayed.undo();
    // Khối ở ngoài được thả trọn vào Frame: nhận Frame đó làm cha.
    const after = buildHierarchy(board.nodes.value.values());
    const entered = storeParents(
      roots.flatMap(({ ref, parent }) => {
        const unit = parent ? undefined : after.get(ref);
        const frame = unit && frameAround(unit, after);
        return unit && frame ? [{ unit, parent: frame }] : [];
      })
    );
    await stayed.save();
    await entered.save();
  }

  /** Đổi khối cha trên màn hình ngay; `save` gửi lệnh, `undo` trả lại như cũ. */
  function storeParents(entries: { unit: Unit; parent: Unit }[]) {
    const changes = entries.flatMap(({ unit, parent }) =>
      unit.nodes.map((node) => ({ id: node.id, groupId: withParent(node, parent.ref) }))
    );
    const before = new Map(
      entries.flatMap(({ unit }) =>
        unit.nodes.map((node) => [node.id, { groupId: node.groupId }] as const)
      )
    );
    const undo = () => {
      if (before.size > 0) board.patchNodes(before);
    };
    if (changes.length > 0) {
      board.patchNodes(new Map(changes.map(({ id, groupId }) => [id, { groupId }])));
    }
    async function save() {
      try {
        for (const command of groupCommands(changes)) await board.dispatch(command);
      } catch {
        undo();
        notify(COMMIT_ERROR_MESSAGE);
      }
    }
    return { save, undo };
  }

  /** Esc khi đang kéo: trả mọi khối về vị trí cũ và KHÔNG gửi lệnh. true nếu đã huỷ. */
  function cancelDrag(): boolean {
    if (!session) return false;
    const { targetId, positions } = session;
    session = null;
    connectors.shift.value = null;
    nodeById(targetId)?.stopDrag();
    restore(positions);
    return true;
  }

  function collectTransforms(ids: string[], resize: boolean): ShapeTransform[] {
    const transforms: ShapeTransform[] = [];
    for (const id of ids) {
      const data = board.nodes.value.get(id);
      const node = nodeById(id);
      if (!data || !node) continue;
      transforms.push({
        id,
        x: node.x(),
        y: node.y(),
        width: resize ? resized(data.width, node.scaleX()) : data.width,
        height: resize ? resized(data.height, node.scaleY()) : data.height,
        rotation: node.rotation(),
      });
    }
    return transforms;
  }

  /** Resize không kéo khối con theo; gộp scale vào width/height rồi reset scale = 1. */
  async function onTransformEnd(id: string) {
    const resizedNode = collectTransforms([id], true);
    // Trước khi đổi cỡ, ghi lại cha con đang suy từ vị trí: thu nhỏ Frame không làm rơi khối bên trong.
    const data = board.nodes.value.get(id);
    const unit = data && unitOf(data, buildHierarchy(board.nodes.value.values()));
    const parents = storeParents(
      (unit ? [unit, ...unit.children] : []).flatMap((item) =>
        item.parent && !item.isParentStored && !item.isConnector
          ? [{ unit: item, parent: item.parent }]
          : []
      )
    );
    const committing = commit([...resizedNode, ...connectors.followTransforms(resizedNode, null)]);
    // Kích thước mới đã lên màn hình ngay trong commit, nên bỏ scale luôn, không chờ backend.
    nodeById(id)?.scale({ x: 1, y: 1 });
    // Bị chặn hoặc lỗi: Transformer có thể đã đổi cả vị trí (kéo handle trái/trên) lẫn scale,
    // nên trả cả hai về dữ liệu thật.
    if (await committing) await parents.save();
    else {
      parents.undo();
      revert([id]);
    }
    getStage()?.batchDraw();
  }

  /** Mouseup không kéo trong nhóm đang chọn: dùng ở CanvasStage để thu hẹp về 1 khối. */
  const wasDragged = () => dragged;
  const resetDragged = () => {
    dragged = false;
  };

  return {
    onDragStart,
    onDragMove,
    onDragEnd,
    onTransformEnd,
    cancelDrag,
    wasDragged,
    resetDragged,
  };
}
