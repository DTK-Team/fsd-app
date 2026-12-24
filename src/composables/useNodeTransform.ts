import { nextTick } from "vue";
import type Konva from "konva";
import type { ShapeTransform } from "@drawteam/contract";
import { withFrameFollowers } from "../lib/canvas/frame";
import { MIN_NODE_SIZE } from "../lib/canvas/tokens";
import type { Board } from "./useBoard";
import type { Selection } from "./useSelection";

interface Options {
  board: Board;
  selection: Selection;
  getStage: () => Konva.Stage | null;
  nodeById: (id: string) => Konva.Node | undefined;
  ensureCanEdit: () => boolean;
  notify: (message: string) => void;
}

interface DragSession {
  targetId: string;
  positions: Map<string, { x: number; y: number }>;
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
    try {
      await board.dispatch({ type: "CommitTransform", transforms: writable });
      return true;
    } catch {
      revert(writable.map((t) => t.id));
      notify(COMMIT_ERROR_MESSAGE);
      return false;
    }
  }

  function onDragStart(e: Konva.KonvaEventObject<DragEvent>) {
    if (e.target === getStage()) return;
    dragged = true;
    const ids = withFrameFollowers(
      [...new Set([e.target.id(), ...writableSelectedIds()])],
      board.nodes.value
    );
    const positions = new Map<string, { x: number; y: number }>();
    for (const id of ids) {
      const node = nodeById(id);
      if (node) positions.set(id, { x: node.x(), y: node.y() });
    }
    session = { targetId: e.target.id(), positions };
  }

  function onDragMove(e: Konva.KonvaEventObject<DragEvent>) {
    const start = session?.positions.get(e.target.id());
    if (!session || !start) return;
    const dx = e.target.x() - start.x;
    const dy = e.target.y() - start.y;
    for (const [id, pos] of session.positions) {
      if (id !== e.target.id()) nodeById(id)?.position({ x: pos.x + dx, y: pos.y + dy });
    }
  }

  async function onDragEnd(e: Konva.KonvaEventObject<DragEvent>) {
    if (e.target === getStage() || !session) return;
    const ids = [...session.positions.keys()];
    session = null;
    await commit(collectTransforms(ids, false));
  }

  /** Esc khi đang kéo: trả mọi khối về vị trí cũ và KHÔNG gửi lệnh. true nếu đã huỷ. */
  function cancelDrag(): boolean {
    if (!session) return false;
    const { targetId, positions } = session;
    session = null;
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
    const accepted = await commit(collectTransforms([id], true));
    if (!accepted) {
      // Bị chặn hoặc lỗi: Transformer có thể đã đổi cả vị trí (kéo handle trái/trên) lẫn scale,
      // nên trả cả hai về dữ liệu thật thay vì chỉ reset scale.
      revert([id]);
      return;
    }
    await nextTick();
    nodeById(id)?.scale({ x: 1, y: 1 });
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
