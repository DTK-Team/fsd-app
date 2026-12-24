<script setup lang="ts">
import { computed, nextTick, ref, watch } from "vue";
import type Konva from "konva";
import type { Context } from "konva/lib/Context";
import type { Shape } from "konva/lib/Shape";
import type { VueKonvaRef } from "vue-konva";
import type { ShapeNode } from "@drawteam/contract";
import { selectedGroups } from "../../lib/canvas/group";
import {
  CANVAS_COLORS,
  MIN_NODE_SIZE,
  ROTATE_ENABLED,
  SELECTION_STROKE_WIDTH,
} from "../../lib/canvas/tokens";

const props = defineProps<{
  ids: string[];
  nodes: Map<string, ShapeNode>;
  canEdit: boolean;
  marquee: { x: number; y: number; width: number; height: number } | null;
  resolveNode: (id: string) => Konva.Node | undefined;
  getScale: () => number;
}>();
const emit = defineEmits<{ (e: "transformend", id: string): void }>();

// Mỗi khối được chọn có một Transformer riêng: multi-select hiện từng khung, không gộp một hộp lớn.
const transformers = new Map<string, VueKonvaRef<Konva.Transformer>>();
function setRef(id: string, el: unknown) {
  if (el) transformers.set(id, el as VueKonvaRef<Konva.Transformer>);
  else transformers.delete(id);
}

// Khối locked không resize được (DRA-24 làm UI khóa).
// Cụm nhiều khối có một khung chung, không resize từng phần.
const groups = computed(() => selectedGroups(props.ids, props.nodes));
const visibleIds = computed(() => {
  const grouped = new Set(groups.value.flat());
  return props.ids.filter((id) => !grouped.has(id) && props.nodes.get(id)?.locked === false);
});

const GROUP_PADDING = 4;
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
        return node ? [node.getClientRect({ relativeTo: node.getLayer() ?? undefined })] : [];
      });
      if (rects.length === 0) continue;
      const x = Math.min(...rects.map((r) => r.x)) - GROUP_PADDING;
      const y = Math.min(...rects.map((r) => r.y)) - GROUP_PADDING;
      const right = Math.max(...rects.map((r) => r.x + r.width)) + GROUP_PADDING;
      const bottom = Math.max(...rects.map((r) => r.y + r.height)) + GROUP_PADDING;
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
      :config="config"
      @transformend="emit('transformend', id)"
    />
    <v-rect v-if="marquee" :config="marqueeConfig" />
  </v-layer>
</template>
