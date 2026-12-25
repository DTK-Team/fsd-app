import { computed, onBeforeUnmount, ref, shallowRef } from "vue";
import type Konva from "konva";
import type { Point } from "../lib/canvas/connector";
import {
  constrainEnd,
  drawnBox,
  isDrawTool,
  isLineTool,
  type DrawToolId,
  type ToolId,
} from "../lib/canvas/tools";

/** Kéo ngắn hơn mức này (px màn hình) thì coi là bấm. */
const CLICK_THRESHOLD = 4;

interface Draft {
  tool: DrawToolId;
  start: Point;
  end: Point;
}

interface Options {
  getStage: () => Konva.Stage | null;
  ensureCanEdit: () => boolean;
  create: (tool: DrawToolId, start: Point, end: Point | null) => void;
}

/** Công cụ đang chọn trên thanh dưới canvas và thao tác kéo để vẽ khối mới. */
export function useDrawTool({ getStage, ensureCanEdit, create }: Options) {
  const tool = ref<ToolId>("select");
  const draft = shallowRef<Draft | null>(null);

  const pointer = (): Point | null => getStage()?.getRelativePointerPosition() ?? null;

  function setTool(next: ToolId) {
    if (isDrawTool(next) && !ensureCanEdit()) return;
    cancelDraft();
    tool.value = next;
  }

  /** true nếu cú nhấn chuột đã được công cụ vẽ xử lý. */
  function begin(): boolean {
    const start = pointer();
    if (!isDrawTool(tool.value) || !start) return false;
    draft.value = { tool: tool.value, start, end: start };
    window.addEventListener("mouseup", finish);
    return true;
  }

  function update(shiftKey: boolean) {
    const point = pointer();
    if (!draft.value || !point) return;
    const { tool: active, start } = draft.value;
    draft.value = {
      ...draft.value,
      end: shiftKey ? constrainEnd(active, start, point) : point,
    };
  }

  function finish() {
    const current = draft.value;
    cancelDraft();
    if (!current) return;
    const { start, end } = current;
    const distance = Math.hypot(end.x - start.x, end.y - start.y) * (getStage()?.scaleX() ?? 1);
    tool.value = "select";
    create(current.tool, start, distance < CLICK_THRESHOLD ? null : end);
  }

  function cancelDraft() {
    window.removeEventListener("mouseup", finish);
    draft.value = null;
  }

  /** Esc: bỏ nét đang vẽ, rồi trở về công cụ Chọn. true nếu có việc để hủy. */
  function escape(): boolean {
    if (tool.value === "select") return false;
    cancelDraft();
    tool.value = "select";
    return true;
  }

  /** Hình xem trước trong lúc kéo. */
  const preview = computed(() => {
    if (!draft.value) return null;
    const { tool: active, start, end } = draft.value;
    return isLineTool(active)
      ? { type: "line" as const, points: [start.x, start.y, end.x, end.y] }
      : {
          type: active === "ellipse" ? ("ellipse" as const) : ("box" as const),
          ...drawnBox(start, end),
        };
  });

  onBeforeUnmount(cancelDraft);
  return { tool, draft, preview, setTool, begin, update, escape };
}
