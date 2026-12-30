import { onBeforeUnmount, onMounted, shallowRef } from "vue";
import type Konva from "konva";
import type { ShapeNode } from "@fsd/contract";
import { deviceSnapAreas, readDevice } from "../lib/canvas/device";
import type { Bounds } from "../lib/canvas/frame";
import { boundsOf, buildHierarchy, isWithin, type DragLimits } from "../lib/canvas/hierarchy";
import {
  buildSnapIndex,
  moveGuides,
  NO_HOLD,
  snapMove,
  snapResize,
  thresholdsAt,
  type Guide,
  type SnapIndex,
} from "../lib/canvas/snapping";

interface Options {
  nodes: () => Map<string, ShapeNode>;
  getStage: () => Konva.Stage | null;
  /** Khối người khác trong phòng đang chọn: không hít theo. */
  isHeld: (id: string) => boolean;
}

interface Session {
  index: SnapIndex;
  /** Khung bao chung lúc bắt đầu. */
  start: Bounds;
}

/** Khung theo toạ độ màn hình của Konva Transformer. */
export interface ScreenBox {
  x: number;
  y: number;
  width: number;
  height: number;
  rotation: number;
}

const clamp = (value: number, min: number, max: number) => Math.min(max, Math.max(min, value));

/** Lập chỉ mục một lần khi bắt đầu kéo/đổi cỡ, mỗi frame chỉ tra cứu. */
export function useSnapping({ nodes, getStage, isHeld }: Options) {
  const guides = shallowRef<Guide[]>([]);
  let session: Session | null = null;
  let hold = NO_HOLD;
  let ctrlHeld = false;
  /** Khung lúc bắt đầu đổi cỡ (toạ độ bản vẽ), để biết cạnh nào đang được kéo. */
  let resizing: Bounds | null = null;

  /** Đích: khối đang nhìn thấy, cùng khối cha với phần đang kéo, và chính khối cha đó. */
  function begin(movingIds: readonly string[]): boolean {
    end();
    const stage = getStage();
    if (!stage) return false;
    const scale = stage.scaleX();
    const view = {
      left: -stage.x() / scale,
      top: -stage.y() / scale,
      right: (stage.width() - stage.x()) / scale,
      bottom: (stage.height() - stage.y()) / scale,
    };
    const moving = new Set(movingIds);
    const units = [...buildHierarchy(nodes().values()).values()].filter(
      (unit) => !unit.isConnector
    );
    const isMoving = (unit: (typeof units)[number]) => unit.nodes.some((n) => moving.has(n.id));
    const roots = units.filter((unit) => isMoving(unit) && !(unit.parent && isMoving(unit.parent)));
    if (roots.length === 0) return false;
    const parent = roots.every((root) => root.parent === roots[0].parent) ? roots[0].parent : null;
    const targets = units.filter(
      (unit) =>
        unit.parent === parent &&
        !roots.some((root) => isWithin(unit, root)) &&
        unit.nodes.some((node) => node.visible) &&
        !unit.nodes.some((node) => isHeld(node.id)) &&
        unit.bounds.left < view.right &&
        unit.bounds.right > view.left &&
        unit.bounds.top < view.bottom &&
        unit.bounds.bottom > view.top
    );
    // Frame thiết bị đang chứa khối, hoặc nằm cạnh khi khối đang được kéo từ ngoài vào.
    const movingFrame = roots.some((root) => root.nodes.some((node) => node.kind === "frame"));
    const frames = movingFrame ? [] : parent ? [parent] : targets;
    const areas = frames.flatMap((unit) =>
      unit.nodes.flatMap((node) => {
        const device = readDevice(node);
        return device ? deviceSnapAreas(device, node) : [];
      })
    );
    session = {
      index: buildSnapIndex(
        targets.map((unit) => unit.bounds),
        parent?.bounds ?? null,
        areas
      ),
      start: boundsOf(roots.flatMap((root) => root.nodes)),
    };
    return true;
  }

  function release() {
    hold = NO_HOLD;
    if (guides.value.length > 0) guides.value = [];
  }

  function end() {
    session = null;
    resizing = null;
    release();
  }

  /** Độ dời đã hít (vẫn trong giới hạn kéo). `disabled`: đang giữ Ctrl/Cmd. */
  function move(dx: number, dy: number, limits: DragLimits, disabled: boolean) {
    const free = {
      dx: clamp(dx, limits.minX, limits.maxX),
      dy: clamp(dy, limits.minY, limits.maxY),
    };
    const stage = getStage();
    if (!session || !stage || disabled) {
      release();
      return free;
    }
    const shifted = (x: number, y: number) => ({
      left: session!.start.left + x,
      top: session!.start.top + y,
      right: session!.start.right + x,
      bottom: session!.start.bottom + y,
    });
    const snapped = snapMove(
      shifted(free.dx, free.dy),
      session.index,
      thresholdsAt(stage.scaleX()),
      hold
    );
    hold = snapped.hold;
    const result = {
      dx: clamp(free.dx + snapped.dx, limits.minX, limits.maxX),
      dy: clamp(free.dy + snapped.dy, limits.minY, limits.maxY),
    };
    guides.value = moveGuides(shifted(result.dx, result.dy), session.index);
    return result;
  }

  /** Dùng trong `boundBoxFunc`. Khối đang xoay không hít khi đổi cỡ. */
  function resize(ids: readonly string[], oldBox: ScreenBox, newBox: ScreenBox): ScreenBox {
    const stage = getStage();
    if (!stage || newBox.rotation !== 0) return newBox;
    const scale = stage.scaleX();
    const toWorld = (box: ScreenBox) => ({
      left: (box.x - stage.x()) / scale,
      top: (box.y - stage.y()) / scale,
      right: (box.x + box.width - stage.x()) / scale,
      bottom: (box.y + box.height - stage.y()) / scale,
    });
    if (!resizing) {
      if (!begin(ids)) return newBox;
      resizing = toWorld(oldBox);
    }
    if (ctrlHeld || !session) {
      release();
      return newBox;
    }
    const start = resizing;
    const next = toWorld(newBox);
    const moved = (side: keyof Bounds) => Math.abs(next[side] - start[side]) > 0.5 / scale;
    const snapped = snapResize(
      next,
      {
        x: moved("left") ? "left" : moved("right") ? "right" : null,
        y: moved("top") ? "top" : moved("bottom") ? "bottom" : null,
      },
      session.index,
      thresholdsAt(scale),
      hold
    );
    hold = snapped.hold;
    guides.value = snapped.guides;
    const { left, top, right, bottom } = snapped.box;
    return {
      x: left * scale + stage.x(),
      y: top * scale + stage.y(),
      width: (right - left) * scale,
      height: (bottom - top) * scale,
      rotation: newBox.rotation,
    };
  }

  const trackCtrl = (e: KeyboardEvent) => {
    ctrlHeld = e.ctrlKey || e.metaKey;
  };
  const forgetCtrl = () => {
    ctrlHeld = false;
  };
  onMounted(() => {
    window.addEventListener("keydown", trackCtrl);
    window.addEventListener("keyup", trackCtrl);
    window.addEventListener("blur", forgetCtrl);
  });
  onBeforeUnmount(() => {
    window.removeEventListener("keydown", trackCtrl);
    window.removeEventListener("keyup", trackCtrl);
    window.removeEventListener("blur", forgetCtrl);
  });

  return { guides, begin, move, resize, end };
}

export type Snapping = ReturnType<typeof useSnapping>;
