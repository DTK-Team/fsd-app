<script setup lang="ts">
import { computed, onMounted, ref } from "vue";
import type Konva from "konva";
import type { Context } from "konva/lib/Context";
import type { Shape } from "konva/lib/Shape";
import type { VueKonvaRef } from "vue-konva";
import type { ShadowDirection, ShapeNode } from "@drawteam/contract";
import { CANVAS_COLORS, NODE_COLORS } from "../../lib/canvas/tokens";
import { DEFAULT_TEXT } from "../../lib/canvas/defaults";
import { measureTextBounds } from "../../lib/canvas/measureText";

const props = defineProps<{ node: ShapeNode; draggable: boolean }>();

const FRAME_LABEL_FONT_SIZE = 12;
const FRAME_LABEL_OFFSET_Y = -18;
const TEXT_PADDING = 12;
const MIN_HIT_SIZE = 10; // đường kẻ mảnh vẫn bấm trúng được
const TEXT_HIGHLIGHT_PAD_X = 4;
const TEXT_HIGHLIGHT_PAD_Y = 2;
const SHADOW_OFFSETS: Record<ShadowDirection, readonly [number, number]> = {
  "bottom-right": [4, 4],
  bottom: [0, 4],
  "bottom-left": [-4, 4],
  right: [4, 0],
  left: [-4, 0],
  "top-right": [4, -4],
  top: [0, -4],
  "top-left": [-4, -4],
};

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

const flipGroupConfig = computed(() => {
  const { width, height, style } = props.node;
  const flipH = Boolean(style.flipH);
  const flipV = Boolean(style.flipV);
  return {
    scaleX: flipH ? -1 : 1,
    scaleY: flipV ? -1 : 1,
    x: flipH ? width : 0,
    y: flipV ? height : 0,
  };
});

function drawThinHitArea(ctx: Context, shape: Shape) {
  const width = Math.max(shape.width(), MIN_HIT_SIZE);
  const height = Math.max(shape.height(), MIN_HIT_SIZE);
  ctx.beginPath();
  ctx.rect((shape.width() - width) / 2, (shape.height() - height) / 2, width, height);
  ctx.closePath();
  ctx.fillStrokeShape(shape);
}

const boxConfig = computed(() => {
  const { width, height, style } = props.node;
  const useGradient = Boolean(style.gradientEnabled && style.fill);
  const dir = style.gradientDirection ?? "south";
  const gradientPoints =
    dir === "north"
      ? { start: { x: 0, y: height }, end: { x: 0, y: 0 } }
      : dir === "east"
        ? { start: { x: 0, y: 0 }, end: { x: width, y: 0 } }
        : dir === "west"
          ? { start: { x: width, y: 0 }, end: { x: 0, y: 0 } }
          : { start: { x: 0, y: 0 }, end: { x: 0, y: height } };

  const dash =
    style.strokeStyle === "dashed"
      ? [8, 4]
      : style.strokeStyle === "dotted"
        ? [2, 4]
        : style.sketch
          ? [10, 3, 2, 3]
          : undefined;

  return {
    width,
    height,
    // Màu nằm trong style của node (đã ghi lúc tạo). "transparent" giữ vùng bắt chuột cho khối text.
    fill: useGradient ? undefined : (style.fill ?? "transparent"),
    fillLinearGradientStartPoint: useGradient ? gradientPoints.start : undefined,
    fillLinearGradientEndPoint: useGradient ? gradientPoints.end : undefined,
    fillLinearGradientColorStops:
      useGradient && style.fill ? [0, style.fill, 1, style.gradientColor ?? "#E4E4E7"] : undefined,
    stroke:
      style.strokeWidth > 0 && props.node.kind !== "navbar"
        ? (style.stroke ?? NODE_COLORS.border)
        : undefined,
    strokeWidth: style.strokeWidth,
    dash,
    lineCap: style.sketch ? ("round" as const) : undefined,
    cornerRadius: style.borderRadius,
    hitFunc: Math.min(width, height) < MIN_HIT_SIZE ? drawThinHitArea : undefined,
    shadowEnabled: Boolean(style.shadow),
    shadowColor: "rgba(9, 9, 11, 0.18)",
    shadowBlur: 10,
    shadowOffsetX: SHADOW_OFFSETS[style.shadowDirection ?? "bottom-right"][0],
    shadowOffsetY: SHADOW_OFFSETS[style.shadowDirection ?? "bottom-right"][1],
    perfectDrawEnabled: false,
  };
});

const typographyStyle = computed(() => {
  const { style } = props.node;
  const fontStyleParts: string[] = [];
  if (style.fontBold) fontStyleParts.push("bold");
  if (style.fontItalic) fontStyleParts.push("italic");
  const decorationParts: string[] = [];
  if (style.textUnderline) decorationParts.push("underline");
  if (style.textStrikethrough) decorationParts.push("line-through");
  return {
    fontFamily: style.fontFamily ?? "Inter, system-ui, sans-serif",
    fontStyle: fontStyleParts.length > 0 ? fontStyleParts.join(" ") : "normal",
    textDecoration: decorationParts.join(" "),
  };
});

const textConfig = computed(() => {
  const { width, height, style } = props.node;
  const centered = isButton.value;
  const full = isTextKind.value || centered;
  const shouldWrap = style.wordWrap ?? isTextKind.value;

  return {
    text: label.value,
    x: full ? 0 : TEXT_PADDING,
    width: full ? width : Math.max(0, width - TEXT_PADDING * 2),
    height,
    align: style.textAlign ?? (centered ? "center" : "left"),
    verticalAlign: style.verticalAlign ?? (isTextKind.value ? "top" : "middle"),
    fontFamily: typographyStyle.value.fontFamily,
    fontSize: style.fontSize,
    fontStyle: typographyStyle.value.fontStyle,
    textDecoration: typographyStyle.value.textDecoration,
    fill: style.color ?? NODE_COLORS.text,
    wrap: shouldWrap ? "word" : "none",
    ellipsis: !shouldWrap,
    listening: false,
    perfectDrawEnabled: false,
  };
});
// Đo kích thước thực tế của vùng chữ bằng helper dùng chung (có cache)
const textBoxConfig = computed(() => {
  const { width, height, style } = props.node;
  if ((!style.textBgColor && !style.textBorderColor) || !label.value) return null;
  const cfg = textConfig.value;
  const { width: textW, height: textH } = measureTextBounds({
    text: cfg.text,
    width: cfg.width,
    height,
    fontFamily: cfg.fontFamily,
    fontSize: cfg.fontSize,
    fontStyle: cfg.fontStyle,
    wrap: cfg.wrap,
    ellipsis: cfg.ellipsis,
  });
  if (textW <= 0 || textH <= 0) return null;

  const rawX =
    cfg.align === "center"
      ? cfg.x + (cfg.width - textW) / 2
      : cfg.align === "right"
        ? cfg.x + (cfg.width - textW)
        : cfg.x;
  const rawY =
    cfg.verticalAlign === "middle"
      ? (height - textH) / 2
      : cfg.verticalAlign === "bottom"
        ? height - textH
        : 0;

  const x = Math.max(0, rawX - TEXT_HIGHLIGHT_PAD_X);
  const y = Math.max(0, rawY - TEXT_HIGHLIGHT_PAD_Y);
  const boxW = Math.min(width - x, textW + TEXT_HIGHLIGHT_PAD_X * 2);
  const boxH = Math.min(height - y, textH + TEXT_HIGHLIGHT_PAD_Y * 2);

  return {
    x,
    y,
    width: boxW,
    height: boxH,
    fill: style.textBgColor ?? undefined,
    stroke: style.textBorderColor ?? undefined,
    strokeWidth: style.textBorderColor ? 1 : 0,
    cornerRadius: 3,
    listening: false,
    perfectDrawEnabled: false,
  };
});

const navbarParts = computed(() => {
  const { width, height, style } = props.node;
  const textColor = style.color ?? NODE_COLORS.text;
  const logoY = (height - NAV.logoSize) / 2;
  const buttonX = width - NAV.padding - NAV.buttonWidth;
  const brandFontStyle =
    style.fontBold === false
      ? style.fontItalic
        ? "italic"
        : "normal"
      : style.fontItalic
        ? "bold italic"
        : "bold";
  const textBox = {
    y: 0,
    height,
    verticalAlign: "middle",
    fontFamily: typographyStyle.value.fontFamily,
    fontStyle: typographyStyle.value.fontStyle,
    textDecoration: typographyStyle.value.textDecoration,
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
      fontStyle: brandFontStyle,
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
      fontFamily: typographyStyle.value.fontFamily,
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
      dash:
        style.strokeStyle === "dashed"
          ? [8, 4]
          : style.strokeStyle === "dotted"
            ? [2, 4]
            : undefined,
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
    <v-group :config="flipGroupConfig">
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
      <template v-else>
        <v-rect v-if="textBoxConfig" :config="textBoxConfig" />
        <v-text v-if="label" :config="textConfig" />
      </template>
    </v-group>
  </v-group>
</template>
