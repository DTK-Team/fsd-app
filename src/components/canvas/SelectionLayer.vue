<script setup lang="ts">
import type { ScreenBox } from "../../composables/useSnapping";
import { nodeBounds } from "../../lib/canvas/frame";
import { clampResize } from "../../lib/canvas/frameRules";
import { unionBounds, type BoxBounds } from "../../lib/canvas/frame";
import { computed, nextTick, ref, watch } from "vue";
import type Konva from "konva";
import type { Context } from "konva/lib/Context";
import type { Shape } from "konva/lib/Shape";
import type { VueKonvaRef } from "vue-konva";
import type { ShapeNode } from "@fsd/contract";
import { isConnector } from "../../lib/canvas/connector";
import type { HandleKey } from "../../composables/useConnectors";
import type { Bounds } from "../../lib/canvas/frame";
import { TEXT_FIELD_NAME } from "../../lib/canvas/textEdit";
import { freedomOf } from "../../lib/canvas/membership";
import { selectedGroups } from "../../lib/canvas/group";
import {
  CANVAS_COLORS,
  CONNECTOR_HANDLE_NAME,
  MAX_LINE_THICKNESS,
  MIN_NODE_SIZE,
  ROTATE_ENABLED,
  SELECTION_STROKE_WIDTH,
} from "../../lib/canvas/tokens";

const props = defineProps<{
  ids: string[];
  nodes: Map<string, ShapeNode>;
  canEdit: boolean;
  marquee: { x: number; y: number; width: number; height: number } | null;
  /** Chốt kéo của dây nối đang chọn: hai đầu, và điểm gấp nếu là dây nhiều đoạn. */
  handles: {
    id: string;
    side: HandleKey;
    kind: "end" | "via" | "add";
    x: number;
    y: number;
    attached: boolean;
  }[];
  snapBounds: Bounds | null;
  /** Chỉnh khung đang đổi cỡ cho hít vào khối khác. */
  snapResize: (ids: string[], oldBox: ScreenBox, newBox: ScreenBox) => ScreenBox;
  /** Điểm bắt dây của khối sắp được nối. */
  snapPorts: { x: number; y: number; active: boolean }[];
  resolveNode: (id: string) => Konva.Node | undefined;
  getScale: () => number;
}>();
const emit = defineEmits<{
  (e: "transformend", id: string): void;
  (e: "group-resize", ids: string[], from: BoxBounds, to: BoxBounds): void;
  (e: "group-preview", ids: string[], from: BoxBounds, to: BoxBounds): void;
  (e: "endpoint-move", id: string, side: HandleKey): void;
  (e: "endpoint-drop"): void;
  (e: "via-remove", id: string, side: HandleKey): void;
}>();

// Mỗi khối được chọn có một Transformer riêng: multi-select hiện từng khung, không gộp một hộp lớn.
const transformers = new Map<string, VueKonvaRef<Konva.Transformer>>();
function setRef(id: string, el: unknown) {
  if (el) transformers.set(id, el as VueKonvaRef<Konva.Transformer>);
  else transformers.delete(id);
}

// Khối locked không resize được (DRA-24 làm UI khóa).
// Khối khóa không đổi cỡ được; dây nối dùng chốt hai đầu thay cho khung.
const isResizable = (node: ShapeNode | undefined) => node?.locked === false && !isConnector(node);

// Component ghép có một khung chung; phần chữ đang chọn riêng có thêm khung nhỏ, không resize được.
const groups = computed(() => selectedGroups(props.ids, props.nodes));
const visibleIds = computed(() => {
  const selected = new Set(props.ids);
  const whole = new Set(groups.value.filter((ids) => ids.every((id) => selected.has(id))).flat());
  return props.ids.filter((id) => !whole.has(id) && isResizable(props.nodes.get(id)));
});

/**
 * Hộp sát phần nhìn thấy của khối. Khung chữ thường rộng hơn chữ, nên khối chữ chỉ tính phần có chữ,
 * để viền chọn khớp với component.
 */
function visibleRect(node: Konva.Node) {
  const relativeTo = node.getLayer() ?? undefined;
  const data = props.nodes.get(node.id());
  const box = node.getClientRect({ relativeTo, skipStroke: true });
  const text = (node as Konva.Group).findOne<Konva.Text>(`.${TEXT_FIELD_NAME}`);
  if (data?.kind !== "text" || data.rotation !== 0 || !text?.text()) return box;
  const width = Math.min(box.width, text.getTextWidth());
  const height = Math.min(box.height, text.textArr.length * text.fontSize());
  const freeX = box.width - width;
  const freeY = box.height - height;
  const align = text.align();
  const vertical = text.verticalAlign();
  return {
    x: box.x + (align === "center" ? freeX / 2 : align === "right" ? freeX : 0),
    y: box.y + (vertical === "middle" ? freeY / 2 : vertical === "bottom" ? freeY : 0),
    width,
    height,
  };
}

/** Component chọn trọn, không phần nào khóa: có một khung chung với chốt đổi cỡ. */
const resizableGroups = computed(() =>
  props.canEdit
    ? groups.value
        .filter((ids) => ids.every((id) => props.nodes.get(id)?.locked === false))
        .map((ids) => ({
          key: ids.join("|"),
          ids,
          box: unionBounds(ids.flatMap((id) => props.nodes.get(id) ?? [])),
        }))
    : []
);

// Khung vô hình để Transformer bám vào; các phần thật được tính lại khi thả chuột.
const proxyConfig = ({ left, top, width, height }: BoxBounds) => ({
  x: left,
  y: top,
  width,
  height,
  scaleX: 1,
  scaleY: 1,
  listening: false,
});

const proxies = new Map<string, VueKonvaRef<Konva.Rect>>();
const groupTransformers = new Map<string, VueKonvaRef<Konva.Transformer>>();
function setProxy(key: string, el: unknown) {
  if (el) proxies.set(key, el as VueKonvaRef<Konva.Rect>);
  else proxies.delete(key);
}
function setGroupTransformer(key: string, el: unknown) {
  if (el) groupTransformers.set(key, el as VueKonvaRef<Konva.Transformer>);
  else groupTransformers.delete(key);
}

type ResizedGroup = { key: string; ids: string[]; box: BoxBounds };

/** Khung đang được kéo tới đâu. */
function proxyBounds(proxy: Konva.Rect, box: BoxBounds): BoxBounds {
  const width = box.width * proxy.scaleX();
  const height = box.height * proxy.scaleY();
  const left = proxy.x();
  const top = proxy.y();
  return { left, top, width, height, right: left + width, bottom: top + height };
}

function onGroupTransform({ key, ids, box }: ResizedGroup) {
  const proxy = proxies.get(key)?.getNode();
  if (proxy) emit("group-preview", ids, box, proxyBounds(proxy, box));
}

function onGroupTransformEnd({ key, ids, box }: ResizedGroup) {
  const proxy = proxies.get(key)?.getNode();
  if (!proxy) return;
  const to = proxyBounds(proxy, box);
  // Trả khung về dữ liệu cũ; lưu được thì dữ liệu mới sẽ đẩy nó sang chỗ mới.
  proxy.setAttrs(proxyConfig(box));
  emit("group-resize", ids, box, to);
}

const groupConfig = computed(() => ({
  listening: false,
  stroke: CANVAS_COLORS.accent,
  strokeWidth: SELECTION_STROKE_WIDTH,
  strokeScaleEnabled: false,
  // Đọc vị trí từ node Konva lúc vẽ để khung đi theo khi đang kéo.
  sceneFunc(ctx: Context, shape: Shape) {
    ctx.beginPath();
    const framed = new Set(resizableGroups.value.map((group) => group.ids[0]));
    for (const ids of groups.value) {
      if (framed.has(ids[0])) continue; // đã có khung của Transformer
      const rects = ids.flatMap((id) => {
        const node = props.resolveNode(id);
        return node ? [visibleRect(node)] : [];
      });
      if (rects.length === 0) continue;
      const x = Math.min(...rects.map((r) => r.x));
      const y = Math.min(...rects.map((r) => r.y));
      const right = Math.max(...rects.map((r) => r.x + r.width));
      const bottom = Math.max(...rects.map((r) => r.y + r.height));
      ctx.rect(x, y, right - x, bottom - y);
    }
    ctx.strokeShape(shape);
  },
}));

const layerRef = ref<VueKonvaRef<Konva.Layer> | null>(null);
/**
 * Khung đổi cỡ đi theo các phần đang được kéo, vị trí đọc từ node Konva chứ chưa có trong dữ liệu.
 * Không kéo thì khung lấy đúng theo dữ liệu: node có thể còn đang lướt dở tới chỗ mới.
 */
function followFrames(dragging: boolean) {
  for (const { key, ids, box } of resizableGroups.value) {
    const proxy = proxies.get(key)?.getNode();
    const data = props.nodes.get(ids[0]);
    const node = props.resolveNode(ids[0]);
    if (!proxy || !data || !node) continue;
    const dx = dragging ? node.x() - data.x : 0;
    const dy = dragging ? node.y() - data.y : 0;
    proxy.position({ x: box.left + dx, y: box.top + dy });
    groupTransformers.get(key)?.getNode().forceUpdate();
  }
}
const redraw = (dragging = false) => {
  followFrames(dragging);
  layerRef.value?.getNode().batchDraw();
};
defineExpose({ redraw });
watch(
  () => props.nodes,
  () => void nextTick(() => redraw())
);

let attachRun = 0;
async function attach() {
  const run = ++attachRun;
  await nextTick();
  if (run !== attachRun) return; // đã có lần attach mới hơn, bỏ lần cũ
  // Chỉ gắn cho Transformer còn hợp lệ theo danh sách chọn hiện hành sau khi Vue đã patch xong.
  const valid = new Set(visibleIds.value);
  for (const [id, tr] of transformers) {
    if (!valid.has(id)) continue;
    const node = props.resolveNode(id);
    tr.getNode().nodes(node ? [node] : []);
  }
  for (const [key, tr] of groupTransformers) {
    const proxy = proxies.get(key)?.getNode();
    if (!proxy) continue;
    tr.getNode().nodes([proxy]);
  }
  redraw();
}
watch([() => props.ids, () => props.nodes, () => props.canEdit], attach);

const isGrouped = (id: string) => groups.value.some((ids) => ids.includes(id));

/** Thêm snapping trước các ràng buộc cỡ sẵn có. */
function withSnap(ids: string[], base: typeof config.value) {
  return {
    ...base,
    boundBoxFunc: (oldBox: ScreenBox, newBox: ScreenBox) =>
      base.boundBoxFunc(oldBox, props.snapResize(ids, oldBox, newBox)),
  };
}

const config = computed(() => ({
  rotateEnabled: ROTATE_ENABLED,
  keepRatio: false,
  flipEnabled: false,
  ignoreStroke: true,
  anchorSize: 9,
  resizeEnabled: props.canEdit,
  borderStroke: CANVAS_COLORS.accent,
  borderStrokeWidth: SELECTION_STROKE_WIDTH,
  anchorStroke: CANVAS_COLORS.accent,
  boundBoxFunc(
    oldBox: { width: number; height: number },
    newBox: { width: number; height: number }
  ) {
    const min = MIN_NODE_SIZE * props.getScale();
    const tooSmall =
      (newBox.width < min && newBox.width < oldBox.width) ||
      (newBox.height < min && newBox.height < oldBox.height);
    return tooSmall ? (oldBox as typeof newBox) : newBox;
  },
}));

type TransformBox = { x: number; y: number; width: number; height: number; rotation: number };

/** Frame đổi cỡ thì dừng ở mép frame bên cạnh. Hộp của Transformer tính theo màn hình. */
function stopAtFrames(id: string, oldBox: TransformBox, newBox: TransformBox): TransformBox {
  const view = layerRef.value?.getNode().getAbsoluteTransform();
  if (!view || newBox.rotation !== 0) return newBox;
  const toWorld = view.copy().invert();
  const boundsOf = ({ x, y, width, height }: TransformBox) => {
    const start = toWorld.point({ x, y });
    const end = toWorld.point({ x: x + width, y: y + height });
    return { left: start.x, top: start.y, right: end.x, bottom: end.y };
  };
  const others = [...props.nodes.values()]
    .filter((node) => node.kind === "frame" && node.id !== id)
    .map(nodeBounds);
  const to = boundsOf(newBox);
  const stopped = clampResize(boundsOf(oldBox), to, others);
  if (stopped === to) return newBox;
  const start = view.point({ x: stopped.left, y: stopped.top });
  const end = view.point({ x: stopped.right, y: stopped.bottom });
  return { ...newBox, ...start, width: end.x - start.x, height: end.y - start.y };
}

/** Đường kẻ chỉ kéo dài theo chiều của nó, không kéo dày thành khối đặc. */
function configFor(id: string) {
  const node = props.nodes.get(id);
  const isUnlocked = node && freedomOf(node);
  if (node?.locked) return { ...config.value, resizeEnabled: false, rotateEnabled: false };
  if (isGrouped(id) && !isUnlocked) return { ...config.value, resizeEnabled: false };
  if (node?.kind === "frame") {
    const { boundBoxFunc } = config.value;
    return {
      ...config.value,
      boundBoxFunc: (oldBox: TransformBox, newBox: TransformBox) =>
        stopAtFrames(id, oldBox, boundBoxFunc(oldBox, newBox) as TransformBox),
    };
  }
  // Khối đã có ảnh giữ tỉ lệ: kéo lệch sẽ cắt mất một phần ảnh.
  if (node?.kind === "image" && node.assetRef) {
    return {
      ...config.value,
      keepRatio: true,
      enabledAnchors: ["top-left", "top-right", "bottom-left", "bottom-right"],
    };
  }
  if (!node || node.kind !== "rect") return withSnap([id], config.value);
  if (node.height <= MAX_LINE_THICKNESS) {
    return { ...config.value, enabledAnchors: ["middle-left", "middle-right"] };
  }
  if (node.width <= MAX_LINE_THICKNESS) {
    return { ...config.value, enabledAnchors: ["top-center", "bottom-center"] };
  }
  return withSnap([id], config.value);
}

const HANDLE_RADIUS = 6;
const ADD_HANDLE_RADIUS = 4;
const handleConfigs = computed(() =>
  props.handles.map((handle) => ({
    handle,
    config: {
      name: CONNECTOR_HANDLE_NAME,
      x: handle.x,
      y: handle.y,
      radius: (handle.kind === "add" ? ADD_HANDLE_RADIUS : HANDLE_RADIUS) / props.getScale(),
      opacity: handle.kind === "add" ? 0.6 : 1,
      hitStrokeWidth: (HANDLE_RADIUS * 2) / props.getScale(),
      fill: handle.attached ? CANVAS_COLORS.accent : "#FFFFFF",
      stroke: CANVAS_COLORS.accent,
      strokeWidth: SELECTION_STROKE_WIDTH,
      strokeScaleEnabled: false,
      draggable: props.canEdit,
    },
  }))
);
/** Nhấp đúp: xóa điểm gấp, hoặc trả đoạn giữa về chính giữa. */
function onHandleDoubleClick(e: Konva.KonvaEventObject<MouseEvent>, id: string, side: HandleKey) {
  e.cancelBubble = true;
  if (props.canEdit && (side === "bend" || side.startsWith("via:"))) emit("via-remove", id, side);
}

function onHandleDragMove(e: Konva.KonvaEventObject<DragEvent>, id: string, side: HandleKey) {
  const circle = e.target;
  emit("endpoint-move", id, side);
  // Chốt đoạn giữa không chạy theo chuột: luôn nằm chính giữa đoạn, đoạn trượt tới đâu theo tới đó.
  if (side !== "bend") return;
  void nextTick(() => {
    const handle = props.handles.find((item) => item.id === id && item.side === side);
    if (handle) circle.position({ x: handle.x, y: handle.y });
  });
}

function onHandleDragEnd(e: Konva.KonvaEventObject<DragEvent>, id: string, side: HandleKey) {
  const circle = e.target;
  emit("endpoint-drop");
  // Konva để chốt ở chỗ thả chuột: đưa về đúng đầu dây (mép khối vừa nối).
  void nextTick(() => {
    const handle = props.handles.find((item) => item.id === id && item.side === side);
    if (handle) circle.position({ x: handle.x, y: handle.y });
  });
}

// Điểm bắt dây hiển thị kiểu draw.io: dấu × xanh lơ, điểm sắp bắt có thêm vầng tròn.
const PORT_COLOR = "#29B6F2";
const PORT_CROSS = "M-3 -3L3 3M3 -3L-3 3";
const PORT_HALO_RADIUS = 8;
const portConfigs = computed(() =>
  props.snapPorts.map(({ x, y }) => ({
    x,
    y,
    data: PORT_CROSS,
    scaleX: 1 / props.getScale(),
    scaleY: 1 / props.getScale(),
    stroke: PORT_COLOR,
    strokeWidth: 1.5,
    strokeScaleEnabled: false,
    listening: false,
  }))
);
const activePortConfig = computed(() => {
  const port = props.snapPorts.find((item) => item.active);
  if (!port) return null;
  return {
    x: port.x,
    y: port.y,
    radius: PORT_HALO_RADIUS / props.getScale(),
    fill: PORT_COLOR,
    opacity: 0.4,
    listening: false,
  };
});

const snapConfig = computed(() => {
  const bounds = props.snapBounds;
  if (!bounds) return null;
  return {
    x: bounds.left,
    y: bounds.top,
    width: bounds.right - bounds.left,
    height: bounds.bottom - bounds.top,
    fill: CANVAS_COLORS.accentFill,
    stroke: CANVAS_COLORS.accent,
    strokeWidth: SELECTION_STROKE_WIDTH,
    strokeScaleEnabled: false,
    listening: false,
  };
});

const marqueeConfig = computed(() => ({
  ...props.marquee,
  fill: CANVAS_COLORS.accentFill,
  stroke: CANVAS_COLORS.accent,
  strokeWidth: 1,
  strokeScaleEnabled: false,
  listening: false,
}));
</script>

<template>
  <v-layer ref="layerRef">
    <v-shape v-if="groups.length > 0" :config="groupConfig" />
    <template v-for="group in resizableGroups" :key="group.key">
      <v-rect :ref="(el: unknown) => setProxy(group.key, el)" :config="proxyConfig(group.box)" />
      <v-transformer
        :ref="(el: unknown) => setGroupTransformer(group.key, el)"
        :config="withSnap(group.ids, config)"
        @transform="onGroupTransform(group)"
        @transformend="onGroupTransformEnd(group)"
      />
    </template>
    <v-transformer
      v-for="id in visibleIds"
      :key="id"
      :ref="(el: unknown) => setRef(id, el)"
      :config="configFor(id)"
      @transformend="emit('transformend', id)"
    />
    <!-- Đã hiện điểm bắt thì không phủ màu lên khối, giống draw.io. -->
    <v-rect v-if="snapConfig && snapPorts.length === 0" :config="snapConfig" />
    <v-circle v-if="activePortConfig" :config="activePortConfig" />
    <v-path v-for="(item, index) in portConfigs" :key="`port-${index}`" :config="item" />
    <v-circle
      v-for="item in handleConfigs"
      :key="`${item.handle.id}-${item.handle.side}`"
      :config="item.config"
      @dragmove="onHandleDragMove($event, item.handle.id, item.handle.side)"
      @dragend="onHandleDragEnd($event, item.handle.id, item.handle.side)"
      @dblclick="onHandleDoubleClick($event, item.handle.id, item.handle.side)"
    />
    <v-rect v-if="marquee" :config="marqueeConfig" />
  </v-layer>
</template>
