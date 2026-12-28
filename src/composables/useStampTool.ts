import { computed, shallowRef, watch, type Ref } from "vue";
import type Konva from "konva";
import type { ShapeNode } from "@fsd/contract";
import { buildBlockNodes, centeredOrigin } from "../lib/canvas/blocks/build";
import { getBlock } from "../lib/canvas/library";
import { draggedBlockId } from "./useBlockDrag";
import type { BlockPreset } from "../lib/canvas/blocks/parts";
import {
  indexByRef,
  isConnector,
  resolveGeometry,
  type ConnectorGeometry,
  type Point,
} from "../lib/canvas/connector";

const GHOST_OPACITY = 0.55;

export interface StampGhost {
  config: { x: number; y: number; opacity: number };
  parts: { node: ShapeNode; geometry: ConnectorGeometry | null }[];
}

interface Options {
  getStage: () => Konva.Stage | null;
  /** Đổi mỗi khi khung nhìn dời hoặc zoom. */
  view: Ref<unknown>;
  ensureCanEdit: () => boolean;
  create: (blockId: string, point: Point) => void;
}

/** Cầm sẵn một khối trong thư viện: hình mờ đi theo con trỏ, bấm vào canvas thì đặt xuống. */
export function useStampTool({ getStage, view, ensureCanEdit, create }: Options) {
  const block = shallowRef<BlockPreset | null>(null);
  const point = shallowRef<Point | null>(null);

  const pointer = (): Point | null => getStage()?.getRelativePointerPosition() ?? null;

  function track() {
    point.value = pointer();
  }
  function leave() {
    point.value = null;
  }
  /** Kéo từ thư viện: sự kiện kéo không cập nhật con trỏ của Konva nên phải nạp tay. */
  function dragOver(e: DragEvent) {
    getStage()?.setPointersPositions(e);
    track();
  }
  // Cuộn hoặc zoom lúc chuột đứng yên: con trỏ đã nằm ở chỗ khác trên canvas.
  watch(view, () => {
    if (point.value) track();
  });

  /** Cầm khối; gọi lại với chính khối đang cầm thì bỏ xuống. */
  function toggle(next: BlockPreset) {
    if (block.value?.id === next.id) block.value = null;
    else if (ensureCanEdit()) block.value = next;
  }

  /** true nếu cú nhấn chuột đã được dùng để đặt khối. */
  function place(): boolean {
    const held = block.value;
    const target = pointer();
    if (!held || !target) return false;
    block.value = null;
    create(held.id, target);
    return true;
  }

  /** true nếu đang cầm khối. */
  function cancel(): boolean {
    if (!block.value) return false;
    block.value = null;
    return true;
  }

  /** Khối đang hiện hình mờ: đang kéo từ thư viện, hoặc đang cầm sẵn. */
  const preview = computed(
    () => (draggedBlockId.value ? getBlock(draggedBlockId.value) : null) ?? block.value
  );
  const ghostParts = computed(() => {
    if (!preview.value) return [];
    const nodes = buildBlockNodes(preview.value, { x: 0, y: 0 }, []);
    const index = indexByRef(nodes);
    return nodes.map((node) => ({
      node,
      geometry: isConnector(node) ? resolveGeometry(node, index) : null,
    }));
  });
  const ghost = computed<StampGhost | null>(() =>
    preview.value && point.value
      ? {
          config: { ...centeredOrigin(preview.value, point.value), opacity: GHOST_OPACITY },
          parts: ghostParts.value,
        }
      : null
  );

  return { block, ghost, toggle, place, cancel, track, leave, dragOver };
}
