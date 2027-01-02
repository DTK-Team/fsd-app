import type Konva from "konva";
import type { ShapeTransform } from "@fsd/contract";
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
import {
  addsFrameOverlap,
  FRAME_OVERLAP_MESSAGE,
  freeShift,
  isExclusiveFrame,
} from "../lib/canvas/frameRules";
import { nodeBounds, type BoxBounds } from "../lib/canvas/frame";
import {
  canScaleNodeFont,
  resizeFontFactor,
  rotateParts,
  resizeParts,
  withGroupMembers,
} from "../lib/canvas/group";
import { MAX_NODE_SIZE, MIN_NODE_SIZE } from "../lib/canvas/tokens";
import { isConnector } from "../lib/canvas/connector";
import {
  isResponsiveTextNode,
  measureAutoTextSize,
  measureWrappedTextHeight,
  scaleFontSize,
} from "../lib/canvas/measureText";
import type { LiveBox } from "../lib/canvas/resizeText";
import type { Board } from "./useBoard";
import type { Connectors } from "./useConnectors";
import type { Selection } from "./useSelection";
import type { Snapping } from "./useSnapping";

interface Options {
  board: Board;
  selection: Selection;
  connectors: Connectors;
  getStage: () => Konva.Stage | null;
  nodeById: (id: string) => Konva.Node | undefined;
  ensureCanEdit: () => boolean;
  notify: (message: string) => void;
  /** Khối người khác đang chọn: không đi theo, không bị đổi. */
  isHeld: (id: string) => boolean;
  snapping: Snapping;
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
  Math.min(MAX_NODE_SIZE, Math.max(Math.min(MIN_NODE_SIZE, size), size * scale));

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
  isHeld,
  snapping,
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
      node.rotation(data.rotation);
    }
    getStage()?.batchDraw();
  }

  /** true nếu lệnh đã được gửi và backend chấp nhận; false nếu bị chặn hoặc lỗi. */
  async function commit(transforms: ShapeTransform[]): Promise<boolean> {
    // Hàng rào cuối: không bao giờ commit khối locked hoặc khi chỉ xem.
    const writable = transforms.filter(
      (t) => board.nodes.value.get(t.id)?.locked === false && !isHeld(t.id)
    );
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
    ).filter((id) => !isHeld(id));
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
    snapping.begin(ids);
  }

  function onDragMove(e: Konva.KonvaEventObject<DragEvent>) {
    const start = session?.positions.get(e.target.id());
    if (!session || !start) return;
    const { dx, dy } = snapping.move(
      e.target.x() - start.x,
      e.target.y() - start.y,
      session.limits,
      e.evt.ctrlKey || e.evt.metaKey
    );
    e.target.position({ x: start.x + dx, y: start.y + dy }); // chạm mép khối cha thì dừng lại
    if (connectors.shift.value) connectors.shift.value = { ...connectors.shift.value, dx, dy };
    for (const [id, pos] of session.positions) {
      if (id !== e.target.id()) nodeById(id)?.position({ x: pos.x + dx, y: pos.y + dy });
    }
  }

  async function onDragEnd(e: Konva.KonvaEventObject<DragEvent>) {
    if (e.target === getStage() || !session) return;
    snapping.end();
    const { roots } = session;
    const ids = [...session.positions.keys()];
    let shift = connectors.shift.value;
    session = null;
    let moved = collectTransforms(
      ids.filter((id) => !isConnector(board.nodes.value.get(id))),
      false
    );
    const push = keepFramesApart(moved);
    if (push.dx || push.dy) {
      moved = moved.map((item) => ({ ...item, x: item.x + push.dx, y: item.y + push.dy }));
      // Đặt thẳng lên node Konva: đẩy về đúng chỗ cũ thì dữ liệu không đổi nên không tự vẽ lại.
      for (const item of moved) nodeById(item.id)?.position({ x: item.x, y: item.y });
      if (shift) shift = { ...shift, dx: shift.dx + push.dx, dy: shift.dy + push.dy };
      getStage()?.batchDraw();
    }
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
        const frame = unit && frameAround(unit, after.values());
        return unit && frame ? [{ unit, parent: frame }] : [];
      })
    );
    await stayed.save();
    await entered.save();
  }

  /** Thả frame đè lên frame khác thì đẩy cả cụm đang kéo ra chỗ trống gần nhất. */
  function keepFramesApart(moved: ShapeTransform[]) {
    const nodes = board.nodes.value;
    const moving = new Map(
      moved.filter((t) => nodes.get(t.id)?.locked === false).map((t) => [t.id, t])
    );
    const frames = [...nodes.values()].filter(isExclusiveFrame);
    return freeShift(
      frames
        .filter((node) => moving.has(node.id))
        .map((node) => nodeBounds({ ...node, ...moving.get(node.id) })),
      frames.filter((node) => !moving.has(node.id)).map(nodeBounds)
    );
  }

  /** Đổi cỡ làm hai frame đè nhau thì không nhận; trả khối về như cũ. */
  function rejectOverlap(transforms: ShapeTransform[], ids: string[]): boolean {
    if (!addsFrameOverlap(board.nodes.value, transforms)) return false;
    notify(FRAME_OVERLAP_MESSAGE);
    revert(ids);
    return true;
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
    snapping.end();
    connectors.shift.value = null;
    nodeById(targetId)?.stopDrag();
    restore(positions);
    return true;
  }

  function normalizeRotation(deg: number): number {
    return ((Math.round(deg) % 360) + 360) % 360;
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
        rotation: normalizeRotation(node.rotation()),
      });
    }
    return transforms;
  }

  /** Resize không kéo khối con theo; gộp scale vào width/height rồi reset scale = 1. */
  async function onTransformEnd(id: string, overrideBox?: LiveBox) {
    snapping.end();
    const data = board.nodes.value.get(id);
    const konvaNode = nodeById(id);
    const isText = Boolean(data && isResponsiveTextNode(data));
    const scaleX = konvaNode ? Math.abs(konvaNode.scaleX()) : 1;
    const scaleY = konvaNode ? Math.abs(konvaNode.scaleY()) : 1;
    // Kéo 4 góc (`keepRatio: true`) làm đổi `scaleY` -> phóng cỡ chữ; kéo 2 thanh dọc hai bên chỉ đổi `scaleX` -> chỉnh chiều ngang, giữ nguyên cỡ chữ.
    const isCornerTextScale = isText && !overrideBox && Math.abs(scaleY - 1) > 0.005;
    const isHorizontalTextResize =
      isText && !overrideBox && !isCornerTextScale && Math.abs(scaleX - 1) > 0.005;
    const singleFontFactor = !isText && !overrideBox ? resizeFontFactor(scaleX, scaleY) : null;
    const singleCanScaleFont = Boolean(data && canScaleNodeFont(data));
    // Xem trước trong lúc kéo đã tính cỡ chữ: dùng đúng số đó.
    const liveFontSize =
      overrideBox?.fontSize !== undefined && overrideBox.fontSize !== data?.style.fontSize
        ? overrideBox.fontSize
        : null;
    const scaledTextFontSize =
      liveFontSize ??
      (data && isCornerTextScale
        ? scaleFontSize(data.style.fontSize, scaleY)
        : data && singleCanScaleFont && singleFontFactor !== null
          ? (() => {
              const next = scaleFontSize(data.style.fontSize, singleFontFactor);
              return next !== data.style.fontSize ? next : null;
            })()
          : null);

    const resizedNode = collectTransforms([id], true);
    if (data && resizedNode[0]) {
      if (overrideBox) {
        resizedNode[0] = {
          ...resizedNode[0],
          x: overrideBox.x,
          y: overrideBox.y,
          width: overrideBox.width,
          height: overrideBox.height,
        };
      } else if (isCornerTextScale && scaledTextFontSize !== null) {
        const nextStyle = { ...data.style, fontSize: scaledTextFontSize };
        const prevNatural = measureAutoTextSize(data.text ?? "", data.style);
        const wasWrapped = data.width < prevNatural.width - 4;
        if (wasWrapped) {
          const nextWidth = Math.max(MIN_NODE_SIZE, Math.round(resizedNode[0].width));
          resizedNode[0] = {
            ...resizedNode[0],
            width: nextWidth,
            height: measureWrappedTextHeight(data.text ?? "", nextWidth, nextStyle),
          };
        } else {
          const fitted = measureAutoTextSize(data.text ?? "", nextStyle);
          resizedNode[0] = {
            ...resizedNode[0],
            width: fitted.width,
            height: fitted.height,
          };
        }
      } else if (isHorizontalTextResize) {
        const nextWidth = Math.max(MIN_NODE_SIZE, Math.round(resizedNode[0].width));
        resizedNode[0] = {
          ...resizedNode[0],
          width: nextWidth,
          height: measureWrappedTextHeight(data.text ?? "", nextWidth, data.style),
        };
      }
    }
    if (rejectOverlap(resizedNode, [id])) return;
    // Trước khi đổi cỡ, ghi lại cha con đang suy từ vị trí: thu nhỏ Frame không làm rơi khối bên trong.
    const unit = data && unitOf(data, buildHierarchy(board.nodes.value.values()));
    const parents = storeParents(
      (unit ? [unit, ...unit.children] : []).flatMap((item) =>
        item.parent && !item.isParentStored && !item.isConnector
          ? [{ unit: item, parent: item.parent }]
          : []
      )
    );
    if (data && scaledTextFontSize !== null) {
      board.patchNodes(new Map([[id, { style: { ...data.style, fontSize: scaledTextFontSize } }]]));
    }
    const committing = commit([...resizedNode, ...connectors.followTransforms(resizedNode, null)]);
    // Kích thước mới đã lên màn hình ngay trong commit, nên bỏ scale luôn, không chờ backend.
    nodeById(id)?.scale({ x: 1, y: 1 });
    // Bị chặn hoặc lỗi: Transformer có thể đã đổi cả vị trí (kéo handle trái/trên) lẫn scale,
    // nên trả cả hai về dữ liệu thật.
    if (await committing) {
      if (data && scaledTextFontSize !== null) {
        try {
          await board.dispatch({
            type: "UpdateProps",
            id,
            patch: { style: { fontSize: scaledTextFontSize } },
          });
        } catch {
          board.patchNodes(new Map([[id, { style: data.style }]]));
          notify(COMMIT_ERROR_MESSAGE);
        }
      }
      await parents.save();
    } else {
      if (data && scaledTextFontSize !== null) {
        board.patchNodes(new Map([[id, { style: data.style }]]));
      }
      parents.undo();
      revert([id]);
    }
    getStage()?.batchDraw();
  }

  /** Đổi cỡ cả component: mọi phần co giãn theo khung chung. */
  async function onGroupResize(ids: string[], from: BoxBounds, to: BoxBounds) {
    snapping.end();
    if (
      Math.abs(from.left - to.left) < 0.01 &&
      Math.abs(from.top - to.top) < 0.01 &&
      Math.abs(from.width - to.width) < 0.01 &&
      Math.abs(from.height - to.height) < 0.01
    ) {
      return;
    }
    const parts = ids.flatMap((id) => board.nodes.value.get(id) ?? []);
    const { transforms: scaled, fonts: fontUpdates } = resizeParts(parts, from, to);
    if (rejectOverlap(scaled, ids)) return;
    const hierarchy = buildHierarchy(board.nodes.value.values());
    const units = new Set(parts.flatMap((node) => unitOf(node, hierarchy) ?? []));
    const parents = storeParents(
      [...units]
        .flatMap((unit) => [unit, ...unit.children])
        .flatMap((item) =>
          item.parent && !item.isParentStored && !item.isConnector
            ? [{ unit: item, parent: item.parent }]
            : []
        )
    );
    const prevStyles = new Map(
      [...fontUpdates.keys()].flatMap((partId) => {
        const cur = board.nodes.value.get(partId);
        return cur ? [[partId, cur.style] as const] : [];
      })
    );
    if (fontUpdates.size > 0) {
      board.patchNodes(
        new Map(
          [...fontUpdates.entries()].flatMap(([partId, fontSize]) => {
            const cur = prevStyles.get(partId);
            return cur ? [[partId, { style: { ...cur, fontSize } }]] : [];
          })
        )
      );
    }
    // Dây bên trong component có thể nằm ở cả hai danh sách; bản tính theo khối mới được giữ.
    const transforms = new Map(
      [...scaled, ...connectors.followTransforms(scaled, null)].map((item) => [item.id, item])
    );
    if (await commit([...transforms.values()])) {
      if (fontUpdates.size > 0) {
        try {
          for (const [partId, fontSize] of fontUpdates) {
            await board.dispatch({
              type: "UpdateProps",
              id: partId,
              patch: { style: { fontSize } },
            });
          }
        } catch {
          board.patchNodes(new Map([...prevStyles.entries()].map(([k, style]) => [k, { style }])));
          notify(COMMIT_ERROR_MESSAGE);
        }
      }
      await parents.save();
    } else {
      if (prevStyles.size > 0) {
        board.patchNodes(new Map([...prevStyles.entries()].map(([k, style]) => [k, { style }])));
      }
      parents.undo();
      revert(ids);
    }
    getStage()?.batchDraw();
  }

  /** Xoay cả nhóm hoặc nhiều khối đang chọn quanh tâm chung. */
  async function onGroupRotate(ids: string[], center: { x: number; y: number }, deltaDeg: number) {
    snapping.end();
    const parts = ids.flatMap((id) => board.nodes.value.get(id) ?? []);
    if (parts.length === 0) return;
    const rotated = rotateParts(parts, center, deltaDeg);
    if (rejectOverlap(rotated, ids)) return;
    const transforms = new Map(
      [...rotated, ...connectors.followTransforms(rotated, null)].map((item) => [item.id, item])
    );
    if (!(await commit([...transforms.values()]))) {
      revert(ids);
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
    onGroupResize,
    onGroupRotate,
    cancelDrag,
    wasDragged,
    resetDragged,
  };
}
