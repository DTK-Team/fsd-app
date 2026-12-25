import { computed, shallowRef } from "vue";
import type { ShapeNode, ShapeTransform } from "@drawteam/contract";
import {
  endPoints,
  findTargetAt,
  indexByRef,
  isConnector,
  readConnector,
  resolveGeometry,
  targetBounds,
  writeConnector,
  type ConnectorGeometry,
  type ConnectorSide,
  type EndpointOverride,
  type Point,
  type Shift,
} from "../lib/canvas/connector";
import type { Board } from "./useBoard";

const SAVE_ERROR_MESSAGE = "Không thể lưu dây nối. Vui lòng thử lại.";
const EPSILON = 0.01;

interface Options {
  board: Board;
  selectedIds: { value: string[] };
  ensureCanEdit: () => boolean;
  notify: (message: string) => void;
}

interface EndpointDrag extends EndpointOverride {
  id: string;
}

const isMoved = (node: ShapeNode, next: ConnectorGeometry) =>
  Math.abs(node.x - next.x) > EPSILON ||
  Math.abs(node.y - next.y) > EPSILON ||
  Math.abs(node.width - next.length) > EPSILON ||
  Math.abs(node.rotation - next.rotation) > EPSILON;

const toTransform = (node: ShapeNode, next: ConnectorGeometry): ShapeTransform => ({
  id: node.id,
  x: next.x,
  y: next.y,
  width: next.length,
  height: node.height,
  rotation: next.rotation,
});

/** Dây nối bám theo khối: tính vị trí, kéo hai đầu và gom vào lệnh CommitTransform. */
export function useConnectors({ board, selectedIds, ensureCanEdit, notify }: Options) {
  /** Độ dời của các khối đang được kéo, để dây chạy theo ngay trong lúc kéo. */
  const shift = shallowRef<Shift | null>(null);
  const endpointDrag = shallowRef<EndpointDrag | null>(null);

  const geometries = computed(() => {
    const result = new Map<string, ConnectorGeometry>();
    const connectors = board.sorted.value.filter(isConnector);
    if (connectors.length === 0) return result;
    const index = indexByRef(board.nodes.value.values());
    for (const node of connectors) {
      const override = endpointDrag.value?.id === node.id ? endpointDrag.value : null;
      result.set(node.id, resolveGeometry(node, index, { shift: shift.value, override }));
    }
    return result;
  });

  /** Hai đầu của dây đang chọn (chỉ khi chọn đúng một dây) để hiện chốt kéo. */
  const handles = computed(() => {
    if (selectedIds.value.length !== 1) return [];
    const node = board.nodes.value.get(selectedIds.value[0]);
    const geometry = node && geometries.value.get(node.id);
    if (!isConnector(node) || !geometry || node.locked) return [];
    const connector = readConnector(node);
    const points = endPoints(geometry);
    return (["from", "to"] as const).map((side) => {
      const drag = endpointDrag.value?.side === side ? endpointDrag.value : null;
      return {
        id: node.id,
        side,
        ...points[side],
        attached: Boolean(drag ? drag.ref : connector[side].ref),
      };
    });
  });

  /** Khung sáng quanh khối sắp được nối. */
  const snapBounds = computed(() =>
    endpointDrag.value?.ref
      ? targetBounds(endpointDrag.value.ref, board.nodes.value.values())
      : null
  );

  function dragEndpoint(id: string, side: ConnectorSide, point: Point) {
    const node = board.nodes.value.get(id);
    if (!isConnector(node)) return;
    const other = readConnector(node)[side === "from" ? "to" : "from"].ref;
    const ref = findTargetAt(point, board.nodes.value.values(), other);
    endpointDrag.value = { id, side, point, ref };
  }

  function cancelEndpoint(): boolean {
    if (!endpointDrag.value) return false;
    endpointDrag.value = null;
    return true;
  }

  async function dropEndpoint() {
    const drag = endpointDrag.value;
    const node = drag && board.nodes.value.get(drag.id);
    const geometry = node && geometries.value.get(node.id);
    if (!drag || !node || !geometry || !ensureCanEdit()) {
      endpointDrag.value = null;
      return;
    }
    const connector = readConnector(node);
    const text = writeConnector({
      ...connector,
      [drag.side]: { ...connector[drag.side], ref: drag.ref },
    });
    // Cập nhật màn hình trước khi lệnh về tới, để dây không giật về chỗ cũ.
    board.patchNodes(new Map([[node.id, { ...toTransform(node, geometry), text }]]));
    endpointDrag.value = null;
    try {
      if (text !== node.text) {
        await board.dispatch({ type: "UpdateProps", id: node.id, patch: { text } });
      }
      await board.dispatch({ type: "CommitTransform", transforms: [toTransform(node, geometry)] });
    } catch {
      board.patchNodes(new Map([[node.id, node]]));
      notify(SAVE_ERROR_MESSAGE);
    }
  }

  /** Các dây đổi vị trí sau khi áp `transforms`; `moved` là lần kéo vừa xong. */
  function followTransforms(transforms: ShapeTransform[], moved: Shift | null): ShapeTransform[] {
    const next = new Map(board.nodes.value);
    for (const { id, ...placement } of transforms) {
      const node = next.get(id);
      if (node) next.set(id, { ...node, ...placement });
    }
    const index = indexByRef(next.values());
    // Khối đã ở chỗ mới; chỉ đầu dây tự do còn cần cộng độ dời.
    const connectorIds = new Set(
      [...(moved?.ids ?? [])].filter((id) => isConnector(board.nodes.value.get(id)))
    );
    const freeShift = moved ? { ...moved, ids: connectorIds } : null;
    return [...board.nodes.value.values()].filter(isConnector).flatMap((node) => {
      const geometry = resolveGeometry(node, index, { shift: freeShift });
      return !node.locked && isMoved(node, geometry) ? [toTransform(node, geometry)] : [];
    });
  }

  return {
    shift,
    geometries,
    handles,
    snapBounds,
    dragEndpoint,
    dropEndpoint,
    cancelEndpoint,
    followTransforms,
  };
}

export type Connectors = ReturnType<typeof useConnectors>;
