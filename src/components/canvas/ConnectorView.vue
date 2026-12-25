<script setup lang="ts">
import { computed } from "vue";
import type { ShapeNode } from "@drawteam/contract";
import { capPaths, readConnector, type ConnectorGeometry } from "../../lib/canvas/connector";
import { measureTextBounds } from "../../lib/canvas/measureText";
import { TEXT_FIELD_NAME } from "../../lib/canvas/textEdit";
import { NODE_COLORS } from "../../lib/canvas/tokens";

const props = defineProps<{
  node: ShapeNode;
  geometry: ConnectorGeometry;
  draggable: boolean;
  editingField?: number | null;
}>();

const HIT_WIDTH = 14;
const LABEL_FONT_SIZE = 12;
const LABEL_FONT = "Inter, system-ui, sans-serif";
const LABEL_MIN_WIDTH = 28; // nhãn trống vẫn có chỗ để double-click gõ vào
const LABEL_GAP = 7;
const END_LABEL_DISTANCE = 6;
const MEASURE_WIDTH = 2000;

const connector = computed(() => readConnector(props.node));
const color = computed(() => props.node.style.stroke ?? NODE_COLORS.text);
const lineWidth = computed(() => Math.max(1, props.node.style.strokeWidth));

const groupConfig = computed(() => ({
  id: props.node.id,
  name: "node",
  x: props.geometry.x,
  y: props.geometry.y,
  rotation: props.geometry.rotation,
  visible: props.node.visible,
  opacity: props.node.style.opacity,
  // Dây đã nối thì đi theo khối, không kéo thân dây.
  draggable:
    props.draggable && !props.node.locked && !connector.value.from.ref && !connector.value.to.ref,
}));

const lineConfig = computed(() => {
  const { strokeStyle } = props.node.style;
  return {
    points: [0, 0, props.geometry.length, 0],
    stroke: color.value,
    strokeWidth: lineWidth.value,
    hitStrokeWidth: HIT_WIDTH,
    dash: strokeStyle === "dashed" ? [8, 4] : strokeStyle === "dotted" ? [2, 4] : undefined,
    perfectDrawEnabled: false,
  };
});

const caps = computed(() => {
  const { open, closed } = capPaths(connector.value, props.geometry.length);
  const base = {
    stroke: color.value,
    strokeWidth: lineWidth.value,
    listening: false,
    perfectDrawEnabled: false,
  };
  return [
    { ...base, data: closed, fill: NODE_COLORS.background },
    { ...base, data: open },
  ].filter((cap) => cap.data);
});

/** Nhãn luôn nằm ngang và lệch sang một bên dây để không đè lên nét. */
const labels = computed(() => {
  const { from, to, label } = connector.value;
  const { length, rotation } = props.geometry;
  const angle = (rotation * Math.PI) / 180;
  const cos = Math.cos(angle);
  const sin = Math.sin(angle);
  // Pháp tuyến hướng lên trên màn hình (dây dọc thì hướng sang phải).
  const flip = cos > 0.001 || (Math.abs(cos) <= 0.001 && sin < 0) ? -1 : 1;
  const place = (text: string, fieldIndex: number, distance: number | null, up: boolean) => {
    const measured = measureTextBounds({
      text,
      width: MEASURE_WIDTH,
      height: LABEL_FONT_SIZE,
      fontFamily: LABEL_FONT,
      fontSize: LABEL_FONT_SIZE,
      fontStyle: "normal",
      wrap: "none",
      ellipsis: false,
    }).width;
    const width = Math.max(LABEL_MIN_WIDTH, Math.ceil(measured) + 2);
    // Khoảng chiếm chỗ của nhãn theo hướng vuông góc và dọc theo dây.
    const across = (Math.abs(sin) * width + Math.abs(cos) * LABEL_FONT_SIZE) / 2 + LABEL_GAP;
    const along = (Math.abs(cos) * width + Math.abs(sin) * LABEL_FONT_SIZE) / 2;
    const fromStart = fieldIndex === 1;
    const x =
      distance === null ? length / 2 : fromStart ? distance + along : length - distance - along;
    return {
      name: TEXT_FIELD_NAME,
      fieldIndex,
      visible: props.editingField !== fieldIndex,
      text,
      x,
      y: across * (up ? flip : -flip),
      width,
      height: LABEL_FONT_SIZE,
      offsetX: width / 2,
      offsetY: LABEL_FONT_SIZE / 2,
      rotation: -rotation,
      align: "center",
      verticalAlign: "middle",
      wrap: "none",
      fontFamily: LABEL_FONT,
      fontSize: LABEL_FONT_SIZE,
      fill: props.node.style.color ?? NODE_COLORS.text,
      listening: false,
      perfectDrawEnabled: false,
    };
  };
  return [
    place(label, 0, null, true),
    place(from.label, 1, END_LABEL_DISTANCE, false),
    place(to.label, 2, END_LABEL_DISTANCE, false),
  ];
});
</script>

<template>
  <v-group :config="groupConfig">
    <v-line :config="lineConfig" />
    <v-path v-for="(cap, index) in caps" :key="`cap-${index}`" :config="cap" />
    <v-text v-for="item in labels" :key="item.fieldIndex" :config="item" />
  </v-group>
</template>
