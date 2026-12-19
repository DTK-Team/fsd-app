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

// Bố cục navbar cố định (contract chỉ có một `text`, dùng làm tên thương hiệu).
// TODO(DRA-4): link và nút của navbar chưa sửa được vì contract chưa có trường riêng.
const NAV = {
  padding: 20,
  logoSize: 32,
  brandGap: 12,
  linksX: 280,
  linkGap: 34,
  linkWidths: [55, 50, 35, 40],
  linksMinWidth: 720,
  buttonWidth: 100,
  buttonHeight: 40,
  buttonRadius: 8,
  logoRadius: 6,
} as const;
const NAV_LINKS = ["Product", "Pricing", "Docs", "About"] as const;
const NAV_BUTTON_LABEL = "Sign up";
const NAV_BRAND_FONT_BOOST = 4;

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
    stroke:
      style.strokeWidth > 0 && props.node.kind !== "navbar"
        ? (style.stroke ?? NODE_COLORS.border)
        : undefined,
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

const navbarParts = computed(() => {
  const { width, height, style } = props.node;
  const textColor = style.color ?? NODE_COLORS.text;
  const logoY = (height - NAV.logoSize) / 2;
  const buttonX = width - NAV.padding - NAV.buttonWidth;
  const textBox = {
    y: 0,
    height,
    verticalAlign: "middle",
    listening: false,
    perfectDrawEnabled: false,
  };
  let linkX = NAV.linksX;
  const links = NAV_LINKS.map((text, i) => {
    const config = { ...textBox, text, x: linkX, fontSize: style.fontSize, fill: textColor };
    linkX += NAV.linkWidths[i] + NAV.linkGap;
    return config;
  });
  return {
    logo: {
      x: NAV.padding,
      y: logoY,
      width: NAV.logoSize,
      height: NAV.logoSize,
      cornerRadius: NAV.logoRadius,
      fill: NODE_COLORS.primary,
      listening: false,
      perfectDrawEnabled: false,
    },
    brand: {
      ...textBox,
      text: label.value,
      x: NAV.padding + NAV.logoSize + NAV.brandGap,
      fontSize: style.fontSize + NAV_BRAND_FONT_BOOST,
      fontStyle: "bold",
      fill: textColor,
    },
    links: width >= NAV.linksMinWidth ? links : [],
    button: {
      x: buttonX,
      y: (height - NAV.buttonHeight) / 2,
      width: NAV.buttonWidth,
      height: NAV.buttonHeight,
      cornerRadius: NAV.buttonRadius,
      fill: NODE_COLORS.primary,
      listening: false,
      perfectDrawEnabled: false,
    },
    buttonLabel: {
      text: NAV_BUTTON_LABEL,
      x: buttonX,
      y: (height - NAV.buttonHeight) / 2,
      width: NAV.buttonWidth,
      height: NAV.buttonHeight,
      align: "center",
      verticalAlign: "middle",
      fontSize: style.fontSize,
      fontStyle: "bold",
      fill: NODE_COLORS.onPrimary,
      listening: false,
      perfectDrawEnabled: false,
    },
    divider: {
      points: [0, height, width, height],
      stroke: style.stroke ?? NODE_COLORS.divider,
      strokeWidth: style.strokeWidth,
      strokeScaleEnabled: false,
      listening: false,
      perfectDrawEnabled: false,
    },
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
    <template v-else-if="node.kind === 'navbar'">
      <v-rect :config="navbarParts.logo" />
      <v-text :config="navbarParts.brand" />
      <v-text v-for="link in navbarParts.links" :key="link.text" :config="link" />
      <v-rect :config="navbarParts.button" />
      <v-text :config="navbarParts.buttonLabel" />
      <v-line v-if="node.style.strokeWidth > 0" :config="navbarParts.divider" />
    </template>
    <template v-else-if="node.kind === 'image'">
      <v-line v-for="(line, index) in imageDiagonalConfigs" :key="index" :config="line" />
    </template>
    <v-text v-else-if="label" :config="textConfig" />
  </v-group>
</template>
