<script setup lang="ts">
import { computed, onMounted, ref } from "vue";
import type Konva from "konva";
import type { VueKonvaRef } from "vue-konva";
import type { ShapeNode } from "@drawteam/contract";
import { CANVAS_COLORS, NODE_COLORS } from "../../lib/canvas/tokens";
import { DEFAULT_TEXT } from "../../lib/canvas/defaults";

const props = defineProps<{ node: ShapeNode; draggable: boolean }>();

const FRAME_LABEL_FONT_SIZE = 12;
const FRAME_LABEL_OFFSET_Y = -18;
const TEXT_PADDING = 12;

const groupRef = ref<VueKonvaRef<Konva.Group> | null>(null);
const boxRef = ref<VueKonvaRef<Konva.Rect> | null>(null);

// Khung Transformer/marquee chỉ tính theo rect nền, không tính nhãn frame nằm ngoài khối.
onMounted(() => {
  const group = groupRef.value?.getNode();
  const box = boxRef.value?.getNode();
  if (!group || !box) return;
  group.getClientRect = (config) => box.getClientRect(config);
});

const groupConfig = computed(() => ({
  id: props.node.id,
  name: "node",
  x: props.node.x,
  y: props.node.y,
  rotation: props.node.rotation,
  visible: props.node.visible,
  opacity: props.node.style.opacity,
  draggable: props.draggable && !props.node.locked,
}));

const isTextKind = computed(() => props.node.kind === "text");
const isButton = computed(() => props.node.kind === "button");
const label = computed(() => props.node.text ?? DEFAULT_TEXT[props.node.kind] ?? "");

const boxConfig = computed(() => {
  const { width, height, style } = props.node;
  return {
    width,
    height,
    // Màu nằm trong style của node (đã ghi lúc tạo). "transparent" giữ vùng bắt chuột cho khối text.
    fill: style.fill ?? "transparent",
    stroke: style.strokeWidth > 0 ? (style.stroke ?? NODE_COLORS.border) : undefined,
    strokeWidth: style.strokeWidth,
    cornerRadius: style.borderRadius,
    perfectDrawEnabled: false,
  };
});

const textConfig = computed(() => {
  const { width, height, style } = props.node;
  const centered = isButton.value;
  const full = isTextKind.value || centered;
  return {
    text: label.value,
    x: full ? 0 : TEXT_PADDING,
    width: full ? width : Math.max(0, width - TEXT_PADDING * 2),
    height,
    align: centered ? "center" : "left",
    verticalAlign: isTextKind.value ? "top" : "middle",
    fontSize: style.fontSize,
    fill: style.color ?? NODE_COLORS.text,
    wrap: isTextKind.value ? "word" : "none",
    ellipsis: !isTextKind.value,
    listening: false,
    perfectDrawEnabled: false,
  };
});

const frameLabelConfig = computed(() => ({
  text: `${props.node.name} (${Math.round(props.node.width)} × ${Math.round(props.node.height)})`,
  y: FRAME_LABEL_OFFSET_Y,
  fontSize: FRAME_LABEL_FONT_SIZE,
  fill: CANVAS_COLORS.label,
  listening: false,
  perfectDrawEnabled: false,
}));

// TODO(DRA-4): tải ảnh thật từ assetRef qua adapter; hiện vẽ khung kèm hai đường chéo (placeholder).
const imageDiagonalConfigs = computed(() => {
  const { width, height } = props.node;
  const common = {
    stroke: props.node.style.stroke ?? NODE_COLORS.text,
    strokeWidth: 1,
    strokeScaleEnabled: false,
    listening: false,
    perfectDrawEnabled: false,
  };
  return [
    { ...common, points: [0, 0, width, height] },
    { ...common, points: [width, 0, 0, height] },
  ];
});
</script>

<template>
  <v-group ref="groupRef" :config="groupConfig">
    <v-rect ref="boxRef" :config="boxConfig" />
    <v-text v-if="node.kind === 'frame'" :config="frameLabelConfig" />
    <template v-else-if="node.kind === 'image'">
      <v-line v-for="(line, index) in imageDiagonalConfigs" :key="index" :config="line" />
    </template>
    <v-text v-else-if="label" :config="textConfig" />
  </v-group>
</template>
