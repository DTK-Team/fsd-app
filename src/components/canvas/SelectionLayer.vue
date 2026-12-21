<script setup lang="ts">
import { computed, nextTick, watch } from "vue";
import type Konva from "konva";
import type { VueKonvaRef } from "vue-konva";
import type { ShapeNode } from "@drawteam/contract";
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
const visibleIds = computed(() => props.ids.filter((id) => props.nodes.get(id)?.locked === false));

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
    return newBox.width < min || newBox.height < min ? (oldBox as typeof newBox) : newBox;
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
  <v-layer>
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
