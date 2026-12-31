import { shallowRef, watch } from "vue";
import type Konva from "konva";
import type { ShapeNode } from "@fsd/contract";
import { isConnector } from "../lib/canvas/connector";
import {
  fitTextSizePreservingWrap,
  isResponsiveTextNode,
  measureAutoTextSize,
} from "../lib/canvas/measureText";
import { canEditText, readField, resolveTextEdit, TEXT_FIELD_NAME } from "../lib/canvas/textEdit";
import { NODE_COLORS } from "../lib/canvas/tokens";
import { groupOf } from "../lib/canvas/membership";
import type { Board } from "./useBoard";
import type { Selection } from "./useSelection";

const LOCKED_MESSAGE = "Khối đang bị khóa, không thể chỉnh sửa.";
const SAVE_ERROR_MESSAGE = "Không thể cập nhật nội dung chữ.";

/** Vị trí (toạ độ client) và kiểu chữ để ô nhập khớp với chữ đang vẽ trên canvas. */
export interface TextEditorLayout {
  left: number;
  top: number;
  width: number;
  height: number;
  rotation: number;
  scale: number;
  fontSize: number;
  fontFamily: string;
  fontStyle: string;
  color: string;
  background: string;
  align: "left" | "center" | "right";
  verticalAlign: "top" | "middle" | "bottom";
  wrap: boolean;
}

export interface TextEditingState {
  nodeId: string;
  fieldIndex: number;
  value: string;
  multiline: boolean;
  /** Chữ một dòng tự nới ô nhập theo nội dung (liên kết của navbar). */
  autoWidth: boolean;
  layout: TextEditorLayout;
}

interface Options {
  board: Board;
  selection: Selection;
  getStage: () => Konva.Stage | null;
  nodeById: (id: string) => Konva.Node | undefined;
  canEdit: () => boolean;
  ensureCanEdit: () => boolean;
  notify: (message: string) => void;
}

/** Sửa chữ trực tiếp trên canvas bằng ô nhập DOM để bộ gõ Telex/VNI hoạt động (DRA-15). */
export function useTextEditor(options: Options) {
  const { board, selection, getStage, nodeById, canEdit, ensureCanEdit, notify } = options;
  const editing = shallowRef<TextEditingState | null>(null);

  function textFields(id: string): Konva.Text[] {
    return (nodeById(id) as Konva.Group | undefined)?.find<Konva.Text>(`.${TEXT_FIELD_NAME}`) ?? [];
  }

  /** Chữ nằm dưới con trỏ, hoặc chữ gần nhất. */
  function fieldAtPointer(id: string): Konva.Text | null {
    const pointer = getStage()?.getPointerPosition();
    const fields = textFields(id);
    if (!pointer || fields.length < 2) return fields[0] ?? null;
    const distance = (field: Konva.Text) => {
      const box = field.getClientRect();
      const dx = Math.max(box.x - pointer.x, pointer.x - (box.x + box.width), 0);
      const dy = Math.max(box.y - pointer.y, pointer.y - (box.y + box.height), 0);
      return Math.hypot(dx, dy);
    };
    return fields.reduce((best, field) => (distance(field) < distance(best) ? field : best));
  }

  /** Bấm vào phần không có chữ của component: mở chữ duy nhất của nó, nếu chỉ có một. */
  function resolveNode(id: string): ShapeNode | null {
    const node = board.nodes.value.get(id);
    if (!node) return null;
    if (canEditText(node)) return node;
    const group = groupOf(node);
    if (!group) return null;
    const parts = [...board.nodes.value.values()].filter(
      (other) => groupOf(other) === group && canEditText(other)
    );
    return parts.length === 1 ? parts[0] : null;
  }

  function measure(node: ShapeNode, field: Konva.Text): TextEditorLayout | null {
    const stage = getStage();
    const group = nodeById(node.id);
    if (!stage || !group) return null;
    const { flipH, flipV } = node.style;
    const width = field.width();
    const height = field.height();
    const connector = isConnector(node);
    const origin = connector
      ? field.getAbsoluteTransform().point({ x: 0, y: 0 }) // nhãn dây luôn nằm ngang
      : group.getAbsoluteTransform().point({
          x: flipH ? node.width - field.x() - width : field.x(),
          y: flipV ? node.height - field.y() - height : field.y(),
        });
    const container = stage.container().getBoundingClientRect();
    return {
      left: container.left + origin.x,
      top: container.top + origin.y,
      width,
      height,
      rotation: connector ? 0 : node.rotation,
      scale: stage.scaleX(),
      fontSize: field.fontSize(),
      fontFamily: field.fontFamily(),
      fontStyle: field.fontStyle(),
      color: String(field.fill()),
      background: connector ? NODE_COLORS.background : (node.style.fill ?? "transparent"),
      align: field.align() as TextEditorLayout["align"],
      verticalAlign: field.verticalAlign() as TextEditorLayout["verticalAlign"],
      wrap: field.wrap() !== "none",
    };
  }

  function open(id: string) {
    const node = resolveNode(id);
    if (!node || !ensureCanEdit()) return;
    if (node.locked) {
      notify(LOCKED_MESSAGE);
      return;
    }
    const field = fieldAtPointer(node.id);
    const layout = field && measure(node, field);
    if (!field || !layout) return;
    const fieldIndex = Number(field.getAttr("fieldIndex") ?? 0);
    selection.select([node.id]);
    const isUnwrappedText =
      isResponsiveTextNode(node) &&
      node.width >= measureAutoTextSize(node.text ?? "", node.style).width - 4;
    editing.value = {
      nodeId: node.id,
      fieldIndex,
      value: readField(node, fieldIndex),
      multiline: node.kind === "text",
      autoWidth:
        isUnwrappedText || isConnector(node) || (node.kind === "navbar" && layout.align === "left"),
      layout,
    };
  }

  function cancel() {
    editing.value = null;
  }

  /** false nếu nội dung chưa hợp lệ: giữ ô nhập để người dùng sửa tiếp. */
  function commit(raw: string): boolean {
    const state = editing.value;
    const node = state && board.nodes.value.get(state.nodeId);
    if (!state || !node) {
      cancel();
      return true;
    }
    const result = resolveTextEdit(node, state.fieldIndex, raw);
    if (result.type === "invalid") {
      notify(result.message);
      return false;
    }
    cancel();
    if (result.type === "save" && ensureCanEdit()) {
      const saveText = async () => {
        await board.dispatch({ type: "UpdateProps", id: node.id, patch: { text: result.text } });
        if (!isResponsiveTextNode(node)) return;
        const latest = board.nodes.value.get(node.id) ?? node;
        const fitted = fitTextSizePreservingWrap(
          result.text,
          node.text ?? "",
          latest.width,
          latest.style
        );
        if (latest.width !== fitted.width || latest.height !== fitted.height) {
          await board.dispatch({
            type: "CommitTransform",
            transforms: [
              {
                id: latest.id,
                x: latest.x,
                y: latest.y,
                width: fitted.width,
                height: fitted.height,
                rotation: latest.rotation,
              },
            ],
          });
        }
      };
      void saveText().catch(() => notify(SAVE_ERROR_MESSAGE));
    }
    return true;
  }

  // Khối bị xóa/khóa từ nơi khác hoặc mất quyền sửa: đóng, không ghi.
  watch([() => board.nodes.value, canEdit], ([nodes, writable]) => {
    if (!editing.value) return;
    const node = nodes.get(editing.value.nodeId);
    if (!node || node.locked || !writable) cancel();
  });

  return { editing, open, commit, cancel };
}
