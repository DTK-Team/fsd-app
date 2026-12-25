<script setup lang="ts">
import { computed, nextTick, ref, watch } from "vue";
import type Konva from "konva";
import type { Context } from "konva/lib/Context";
import type { Shape } from "konva/lib/Shape";
import type { VueKonvaRef } from "vue-konva";
import type { ShapeNode } from "@drawteam/contract";
import { isConnector, type ConnectorSide } from "../../lib/canvas/connector";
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
  /** Chốt kéo hai đầu của dây nối đang chọn. */
  handles: { id: string; side: ConnectorSide; x: number; y: number; attached: boolean }[];
  snapBounds: Bounds | null;
  resolveNode: (id: string) => Konva.Node | undefined;
  getScale: () => number;
}>();
const emit = defineEmits<{
  (e: "transformend", id: string): void;
  (e: "endpoint-move", id: string, side: ConnectorSide): void;
  (e: "endpoint-drop"): void;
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

const groupConfig = computed(() => ({
  listening: false,
  stroke: CANVAS_COLORS.accent,
  strokeWidth: SELECTION_STROKE_WIDTH,
  strokeScaleEnabled: false,
  // Đọc vị trí từ node Konva lúc vẽ để khung đi theo khi đang kéo.
  sceneFunc(ctx: Context, shape: Shape) {
    ctx.beginPath();
    for (const ids of groups.value) {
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
const redraw = () => layerRef.value?.getNode().batchDraw();
defineExpose({ redraw });
watch(
  () => props.nodes,
  () => void nextTick(redraw)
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
  transformers.values().next().value?.getNode().getLayer()?.batchDraw();
}
watch([() => props.ids, () => props.nodes, () => props.canEdit], attach);

const isGrouped = (id: string) => groups.value.some((ids) => ids.includes(id));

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

/** Đường kẻ chỉ kéo dài theo chiều của nó, không kéo dày thành khối đặc. */
function configFor(id: string) {
  const node = props.nodes.get(id);
  const isUnlocked = node && freedomOf(node);
  if (isGrouped(id) && !isUnlocked) return { ...config.value, resizeEnabled: false };
  if (!node || node.kind !== "rect") return config.value;
  if (node.height <= MAX_LINE_THICKNESS) {
    return { ...config.value, enabledAnchors: ["middle-left", "middle-right"] };
  }
  if (node.width <= MAX_LINE_THICKNESS) {
    return { ...config.value, enabledAnchors: ["top-center", "bottom-center"] };
  }
  return config.value;
}

const HANDLE_RADIUS = 6;
const handleConfigs = computed(() =>
  props.handles.map((handle) => ({
    handle,
    config: {
      name: CONNECTOR_HANDLE_NAME,
      x: handle.x,
      y: handle.y,
      radius: HANDLE_RADIUS / props.getScale(),
      hitStrokeWidth: (HANDLE_RADIUS * 2) / props.getScale(),
      fill: handle.attached ? CANVAS_COLORS.accent : "#FFFFFF",
      stroke: CANVAS_COLORS.accent,
      strokeWidth: SELECTION_STROKE_WIDTH,
      strokeScaleEnabled: false,
      draggable: props.canEdit,
    },
  }))
);
function onHandleDragEnd(e: Konva.KonvaEventObject<DragEvent>, id: string, side: ConnectorSide) {
  const circle = e.target;
  emit("endpoint-drop");
  // Konva để chốt ở chỗ thả chuột: đưa về đúng đầu dây (mép khối vừa nối).
  void nextTick(() => {
    const handle = props.handles.find((item) => item.id === id && item.side === side);
    if (handle) circle.position({ x: handle.x, y: handle.y });
  });
}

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
    <v-transformer
      v-for="id in visibleIds"
      :key="id"
      :ref="(el: unknown) => setRef(id, el)"
      :config="configFor(id)"
      @transformend="emit('transformend', id)"
    />
    <v-rect v-if="snapConfig" :config="snapConfig" />
    <v-circle
      v-for="item in handleConfigs"
      :key="`${item.handle.id}-${item.handle.side}`"
      :config="item.config"
      @dragmove="emit('endpoint-move', item.handle.id, item.handle.side)"
      @dragend="onHandleDragEnd($event, item.handle.id, item.handle.side)"
    />
    <v-rect v-if="marquee" :config="marqueeConfig" />
  </v-layer>
</template>
