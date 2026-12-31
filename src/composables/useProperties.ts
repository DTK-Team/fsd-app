import { computed, onBeforeUnmount, onMounted, ref, shallowRef, watch, type Ref } from "vue";
import type { ShapeNode, ShapeStylePatch, ShapeTransform } from "@fsd/contract";
import type { BackendAdapter } from "../adapters/backendAdapter";
import { useBoard, type Board } from "./useBoard";
import { addsFrameOverlap, FRAME_OVERLAP_MESSAGE } from "../lib/canvas/frameRules";
import { computeReorder, type ZOrderOp } from "../lib/canvas/zorder";
import {
  buildTransformCommand,
  hasTextSupport,
  MAX_FRAME_NAME_LENGTH,
  type TransformField,
} from "../lib/inspector/propertyUtils";
import { notify } from "../lib/notify";
import { fitTextSizePreservingWrap, isResponsiveTextNode } from "../lib/canvas/measureText";

export function useProperties(
  adapter: BackendAdapter,
  boardId: Ref<string>,
  selectedIds: Ref<string[]>,
  canEdit: Ref<boolean>
) {
  const boardRef = shallowRef<Board | null>(null);
  const errorMessage = ref<string | null>(null);

  async function mountBoard(id: string) {
    boardRef.value?.close();
    const nextBoard = useBoard(adapter, id);
    boardRef.value = nextBoard;
    errorMessage.value = null;
    try {
      await nextBoard.open();
    } catch (err: unknown) {
      errorMessage.value =
        err instanceof Error ? err.message : "Không thể đồng bộ thuộc tính Board.";
    }
  }

  onMounted(() => {
    void mountBoard(boardId.value);
  });

  watch(boardId, (nextId) => {
    void mountBoard(nextId);
  });

  onBeforeUnmount(() => {
    boardRef.value?.close();
    boardRef.value = null;
  });

  const selectedNodes = computed<ShapeNode[]>(() => {
    const map = boardRef.value?.nodes.value;
    if (!map) return [];
    const result: ShapeNode[] = [];
    for (const id of selectedIds.value) {
      const node = map.get(id);
      if (node) result.push(node);
    }
    return result;
  });

  const allLocked = computed(
    () => selectedNodes.value.length > 0 && selectedNodes.value.every((n) => n.locked)
  );

  const isReadOnly = computed(() => !canEdit.value || allLocked.value);

  const hasTextNode = computed(() => selectedNodes.value.some((n) => hasTextSupport(n.kind)));

  function ensureWritable(): Board | null {
    if (!canEdit.value) {
      notify.readOnly();
      return null;
    }
    if (allLocked.value) {
      notify.locked();
      return null;
    }
    return boardRef.value;
  }

  async function commitTransform(
    field: TransformField,
    value: number,
    constrainProportions = false
  ): Promise<void> {
    const board = ensureWritable();
    if (!board) return;
    const command = buildTransformCommand(selectedNodes.value, field, value, constrainProportions);
    if (!command) return;
    if (
      command.type === "CommitTransform" &&
      addsFrameOverlap(board.nodes.value, command.transforms)
    ) {
      notify.error(FRAME_OVERLAP_MESSAGE, { id: "props:frame-overlap" });
      return;
    }
    try {
      await board.dispatch(command);
    } catch (err: unknown) {
      console.error("[useProperties] CommitTransform thất bại:", err);
      notify.error("Không thể cập nhật kích thước", {
        description: "Thay đổi vị trí hoặc kích thước chưa được lưu. Vui lòng thử lại.",
        id: "props:transform-error",
      });
    }
  }

  async function setLocked(locked: boolean): Promise<void> {
    if (!canEdit.value) {
      notify.readOnly();
      return;
    }
    const board = boardRef.value;
    if (!board || selectedNodes.value.length === 0) return;
    try {
      for (const node of selectedNodes.value) {
        await board.dispatch({
          type: "UpdateProps",
          id: node.id,
          patch: { locked },
        });
      }
    } catch (err: unknown) {
      console.error("[useProperties] UpdateProps(locked) thất bại:", err);
      notify.error("Không thể thay đổi trạng thái khóa", {
        description: "Vui lòng thử lại sau giây lát.",
        id: "props:lock-error",
      });
    }
  }

  async function updateStyle(stylePatch: ShapeStylePatch): Promise<void> {
    const board = ensureWritable();
    if (!board) return;
    const targets = selectedNodes.value.filter((node) => !node.locked);
    if (targets.length === 0) return;
    try {
      const refitTransforms: ShapeTransform[] = [];
      const typographyChanged =
        stylePatch.fontSize !== undefined ||
        stylePatch.fontFamily !== undefined ||
        stylePatch.fontBold !== undefined ||
        stylePatch.fontItalic !== undefined;
      for (const node of targets) {
        await board.dispatch({
          type: "UpdateProps",
          id: node.id,
          patch: { style: stylePatch },
        });
        if (typographyChanged && isResponsiveTextNode(node)) {
          const latest = board.nodes.value.get(node.id) ?? node;
          const nextStyle = { ...latest.style, ...stylePatch };
          const fitted = fitTextSizePreservingWrap(
            latest.text ?? "",
            node.text ?? "",
            latest.width,
            nextStyle,
            node.style
          );
          if (latest.width !== fitted.width || latest.height !== fitted.height) {
            refitTransforms.push({
              id: latest.id,
              x: latest.x,
              y: latest.y,
              width: fitted.width,
              height: fitted.height,
              rotation: latest.rotation,
            });
          }
        }
      }
      if (refitTransforms.length > 0) {
        await board.dispatch({ type: "CommitTransform", transforms: refitTransforms });
      }
    } catch (err: unknown) {
      console.error("[useProperties] UpdateProps(style) thất bại:", err);
      notify.error("Không thể cập nhật giao diện khối", {
        description: "Thuộc tính kiểu dáng chưa được lưu. Vui lòng thử lại.",
        id: "props:style-error",
      });
    }
  }

  let textDispatchInFlight = false;
  let pendingTextPayload: { board: Board; ids: string[]; text: string } | null = null;

  async function drainTextQueue(): Promise<void> {
    if (textDispatchInFlight) return;
    textDispatchInFlight = true;
    try {
      while (pendingTextPayload) {
        const current = pendingTextPayload;
        pendingTextPayload = null;
        const refitTransforms: ShapeTransform[] = [];
        for (const id of current.ids) {
          const prevNode = current.board.nodes.value.get(id);
          await current.board.dispatch({
            type: "UpdateProps",
            id,
            patch: { text: current.text },
          });
          const latest = current.board.nodes.value.get(id);
          if (latest && isResponsiveTextNode(latest)) {
            const fitted = fitTextSizePreservingWrap(
              current.text,
              prevNode?.text ?? "",
              latest.width,
              latest.style
            );
            if (latest.width !== fitted.width || latest.height !== fitted.height) {
              refitTransforms.push({
                id: latest.id,
                x: latest.x,
                y: latest.y,
                width: fitted.width,
                height: fitted.height,
                rotation: latest.rotation,
              });
            }
          }
        }
        if (refitTransforms.length > 0) {
          await current.board.dispatch({ type: "CommitTransform", transforms: refitTransforms });
        }
      }
    } catch (err: unknown) {
      pendingTextPayload = null;
      console.error("[useProperties] UpdateProps(text) thất bại:", err);
      notify.error("Không thể cập nhật nội dung chữ", {
        description: "Nội dung vừa sửa chưa được đồng bộ. Vui lòng thử lại.",
        id: "props:text-error",
      });
    } finally {
      textDispatchInFlight = false;
    }
  }

  async function updateText(text: string): Promise<void> {
    const board = ensureWritable();
    if (!board) return;
    const ids = selectedNodes.value
      .filter((node) => !node.locked && hasTextSupport(node.kind))
      .map((node) => node.id);
    if (ids.length === 0) return;
    pendingTextPayload = { board, ids, text };
    await drainTextQueue();
  }

  async function updateName(rawName: string, targetId?: string): Promise<void> {
    if (!canEdit.value) {
      notify.readOnly();
      return;
    }
    const board = boardRef.value;
    if (!board) return;
    const target = targetId
      ? board.nodes.value.get(targetId)
      : selectedNodes.value.length === 1
        ? selectedNodes.value[0]
        : undefined;
    if (!target) return;
    if (target.locked) {
      notify.locked();
      return;
    }
    const trimmed = rawName.trim().slice(0, MAX_FRAME_NAME_LENGTH);
    if (!trimmed || trimmed === target.name) return;
    try {
      await board.dispatch({
        type: "UpdateProps",
        id: target.id,
        patch: { name: trimmed },
      });
    } catch (err: unknown) {
      console.error("[useProperties] UpdateProps(name) thất bại:", err);
      notify.error("Không thể đổi tên Frame", {
        description: "Thay đổi tên chưa được lưu. Vui lòng thử lại.",
        id: "props:name-error",
      });
    }
  }

  async function reorderLayer(op: ZOrderOp): Promise<void> {
    const board = ensureWritable();
    if (!board) return;
    const ids = selectedNodes.value.filter((node) => !node.locked).map((node) => node.id);
    if (ids.length === 0) return;
    const changes = computeReorder(board.sorted.value, ids, op);
    if (changes.length === 0) return;
    board.patchZIndex(changes);
    try {
      for (const change of changes) {
        await board.dispatch({ type: "ReorderLayer", ...change });
      }
    } catch (err: unknown) {
      console.error("[useProperties] ReorderLayer thất bại:", err);
      notify.error("Không thể thay đổi thứ tự lớp", {
        description: "Thứ tự hiển thị chưa được lưu. Vui lòng thử lại.",
        id: "props:reorder-error",
      });
    }
  }

  return {
    selectedNodes,
    allLocked,
    isReadOnly,
    hasTextNode,
    errorMessage,
    commitTransform,
    setLocked,
    updateStyle,
    updateText,
    updateName,
    reorderLayer,
  };
}
