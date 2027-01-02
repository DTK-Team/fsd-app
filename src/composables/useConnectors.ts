import { computed, shallowRef } from "vue";
import type { ShapeNode, ShapeTransform } from "@fsd/contract";
import {
  bendHandle,
  endPoints,
  findTargetAt,
  indexByRef,
  isConnector,
  nearestPort,
  portsOf,
  readConnector,
  resolveGeometry,
  targetBounds,
  toVia,
  viaReference,
  writeConnector,
  type ConnectorGeometry,
  type ConnectorSide,
  type EndpointOverride,
  type Point,
  type Shift,
  type Via,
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

/** Chốt kéo: hai đầu dây, điểm gấp đã có ("via:i"), chỗ thêm điểm gấp ở giữa đoạn ("add:i"). */
export type HandleKey = ConnectorSide | `via:${number}` | `add:${number}` | "bend";

interface ViaDrag {
  id: string;
  key: HandleKey;
  point: Point;
  via: Via[];
}

interface BendDrag {
  id: string;
  bend: number;
  point: Point;
}

const isSide = (key: HandleKey): key is ConnectorSide => key === "from" || key === "to";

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

  const viaDrag = shallowRef<ViaDrag | null>(null);

  const bendDrag = shallowRef<BendDrag | null>(null);

  const geometries = computed(() => {
    const result = new Map<string, ConnectorGeometry>();
    const connectors = board.sorted.value.filter(isConnector);
    if (connectors.length === 0) return result;
    const index = indexByRef(board.nodes.value.values());
    for (const node of connectors) {
      const override = endpointDrag.value?.id === node.id ? endpointDrag.value : null;
      const via = viaDrag.value?.id === node.id ? viaDrag.value.via : null;
      const bend = bendDrag.value?.id === node.id ? bendDrag.value.bend : null;
      const options = { shift: shift.value, override, via, bend };
      result.set(node.id, resolveGeometry(node, index, options));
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
    const ends = (["from", "to"] as const).map((side) => {
      const drag = endpointDrag.value?.side === side ? endpointDrag.value : null;
      return {
        id: node.id,
        side: side as HandleKey,
        kind: "end" as "end" | "via" | "add",
        ...points[side],
        attached: Boolean(drag ? drag.ref : connector[side].ref),
      };
    });
    // Đang kéo đoạn giữa mà đường phải né khối thì vẫn giữ chốt dưới con trỏ, kẻo mất giữa chừng.
    const dragged = bendDrag.value?.id === node.id ? bendDrag.value : null;
    const grip =
      bendHandle(geometry, connector.route) ?? (dragged ? { point: dragged.point } : null);
    if (grip) {
      const key: HandleKey = "bend";
      return [
        ...ends,
        { id: node.id, side: key, kind: "via" as const, ...grip.point, attached: false },
      ];
    }
    if (connector.route !== "poly") return ends;
    // Lấy vị trí theo dữ liệu đã lưu để danh sách chốt không đổi giữa lúc đang kéo.
    const stored = resolveGeometry(node, indexByRef(board.nodes.value.values()));
    const { from, to } = endPoints(stored);
    const path = [from, ...(stored.via ?? []), to];
    const handle = (kind: "via" | "add", index: number, { x, y }: Point) => {
      const side: HandleKey = `${kind}:${index}`;
      const drag = viaDrag.value?.key === side ? viaDrag.value.point : null;
      return { id: node.id, side, kind, x, y, ...drag, attached: false };
    };
    return [
      ...ends,
      ...path
        .slice(1)
        .map((point, i) =>
          handle("add", i, { x: (path[i].x + point.x) / 2, y: (path[i].y + point.y) / 2 })
        ),
      ...path.slice(1, -1).map((point, i) => handle("via", i, point)),
    ];
  });

  /** Khung sáng quanh khối sắp được nối. */
  const snapBounds = computed(() =>
    endpointDrag.value?.ref
      ? targetBounds(endpointDrag.value.ref, board.nodes.value.values())
      : null
  );

  /** 16 điểm bắt của khối sắp được nối; điểm đang bắt được tô đậm. */
  const snapPorts = computed(() => {
    const drag = endpointDrag.value;
    if (!drag?.ref) return [];
    return portsOf(drag.ref, board.nodes.value.values()).map((point, i) => ({
      ...point,
      active: i === drag.port,
    }));
  });

  function dragEndpoint(id: string, side: HandleKey, point: Point) {
    const node = board.nodes.value.get(id);
    if (!isConnector(node)) return;
    const connector = readConnector(node);
    if (side === "bend") {
      const index = indexByRef(board.nodes.value.values());
      // Đo từ chính giữa, theo phương mà đoạn giữa trượt được.
      const centered = { ...node, text: writeConnector({ ...connector, bend: 0 }) };
      const straight = { ...resolveGeometry(centered, index), path: undefined };
      const middle = bendHandle(straight, connector.route);
      if (middle) {
        bendDrag.value = { id, bend: point[middle.axis] - middle.point[middle.axis], point };
      }
      return;
    }
    if (!isSide(side)) {
      const [kind, position] = side.split(":");
      const reference = viaReference(node, indexByRef(board.nodes.value.values()));
      const via = [...(connector.via ?? [])];
      via.splice(Number(position), kind === "add" ? 0 : 1, toVia(point, reference));
      viaDrag.value = { id, key: side, point, via };
      return;
    }
    // Vòng tự nối được phép gắn cả hai đầu vào cùng một khối.
    const other =
      connector.route === "loop" ? null : connector[side === "from" ? "to" : "from"].ref;
    const ref = findTargetAt(point, board.nodes.value.values(), other);
    const port = ref ? nearestPort(ref, point, board.nodes.value.values()) : undefined;
    endpointDrag.value = { id, side, point, ref, port };
  }

  function cancelEndpoint(): boolean {
    if (!endpointDrag.value && !viaDrag.value && !bendDrag.value) return false;
    bendDrag.value = null;
    endpointDrag.value = null;
    viaDrag.value = null;
    return true;
  }

  /** Lưu dây đã sửa; cập nhật màn hình trước để dây không giật về chỗ cũ. */
  async function commitWire(node: ShapeNode, text: string, geometry: ConnectorGeometry) {
    board.patchNodes(new Map([[node.id, { ...toTransform(node, geometry), text }]]));
    endpointDrag.value = null;
    viaDrag.value = null;
    bendDrag.value = null;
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

  function commitBend(node: ShapeNode, bend: number) {
    const text = writeConnector({ ...readConnector(node), bend: Math.round(bend) });
    const index = indexByRef(board.nodes.value.values());
    return commitWire(node, text, resolveGeometry({ ...node, text }, index));
  }

  function commitVia(node: ShapeNode, via: Via[]) {
    const text = writeConnector({ ...readConnector(node), via });
    const index = indexByRef(board.nodes.value.values());
    return commitWire(node, text, resolveGeometry({ ...node, text }, index));
  }

  async function dropEndpoint() {
    const slid = bendDrag.value;
    if (slid) {
      const wire = board.nodes.value.get(slid.id);
      if (wire && ensureCanEdit()) return commitBend(wire, slid.bend);
      bendDrag.value = null;
      return;
    }
    const drag = endpointDrag.value ?? viaDrag.value;
    const node = drag && board.nodes.value.get(drag.id);
    const geometry = node && geometries.value.get(node.id);
    if (!drag || !node || !geometry || !ensureCanEdit()) {
      endpointDrag.value = null;
      viaDrag.value = null;
      return;
    }
    if ("via" in drag) return commitVia(node, drag.via);
    const connector = readConnector(node);
    const text = writeConnector({
      ...connector,
      [drag.side]: { ...connector[drag.side], ref: drag.ref, port: drag.port },
    });
    // Nối cả hai đầu vào một khối thì vòng mới ôm góc khối nên phải tính lại. Tính từ vị trí vừa
    // kéo, không phải từ dữ liệu cũ, kẻo đầu dây tự do bật về chỗ trước khi kéo.
    const { x, y, length: width, rotation } = geometry;
    const index = indexByRef(board.nodes.value.values());
    await commitWire(node, text, resolveGeometry({ ...node, x, y, width, rotation, text }, index));
  }

  /** Nhấp đúp: xóa điểm gấp, hoặc trả đoạn giữa về chính giữa. */
  async function removeVia(id: string, key: HandleKey) {
    const node = board.nodes.value.get(id);
    if (!isConnector(node) || !ensureCanEdit()) return;
    if (key === "bend") return commitBend(node, 0);
    const via = [...(readConnector(node).via ?? [])];
    via.splice(Number(key.split(":")[1]), 1);
    await commitVia(node, via);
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
    snapPorts,
    dragEndpoint,
    dropEndpoint,
    removeVia,
    cancelEndpoint,
    followTransforms,
  };
}

export type Connectors = ReturnType<typeof useConnectors>;
