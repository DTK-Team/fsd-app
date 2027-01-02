<script setup lang="ts">
import { drawEntity } from "../../lib/canvas/drawEntity";
import { isEntity, readEntity } from "../../lib/canvas/entity";
import { deviceShapes, readDevice } from "../../lib/canvas/device";
import { fastModeOf, installFastDraw } from "../../lib/canvas/fastDraw";
import type { Bounds } from "../../lib/canvas/frame";
import { useImageAssets } from "../../composables/useImageAssets";
import { coverCrop } from "../../lib/canvas/imageFile";
import { computed, onBeforeUnmount, onMounted, ref, watch } from "vue";
import Konva from "konva";
import type { Context } from "konva/lib/Context";
import type { Shape } from "konva/lib/Shape";
import type { VueKonvaRef } from "vue-konva";
import { isEllipseShape, isPolygonKind, outlinePoints } from "../../lib/canvas/shapes";
import type { ShadowDirection, ShapeNode } from "@fsd/contract";
import { CANVAS_COLORS, MAX_LINE_THICKNESS, NODE_COLORS } from "../../lib/canvas/tokens";
import { measureTextBounds } from "../../lib/canvas/measureText";
import { parseNavbarText } from "../../lib/canvas/navbar";
import { nodeText, TEXT_FIELD_NAME } from "../../lib/canvas/textEdit";

const props = defineProps<{
  node: ShapeNode;
  draggable: boolean;
  /** Nằm trong frame chưa được nhấp đúp vào: chuột xuyên qua, trúng frame. */
  sealed?: boolean;
  /** Đang đổi cỡ: vẽ ngay đúng chỗ, không lướt tới. */
  instant?: boolean;
  /** Chữ đang sửa bằng ô nhập DOM: ẩn trên canvas để không vẽ chồng hai lần. */
  editingField?: number | null;
  /** Cắt phần tràn ra ngoài khối cha. */
  clipFunc?: (ctx: Context, group: Konva.Container) => void;
  /** Vùng cắt đó theo toạ độ bản vẽ. */
  clipArea?: () => Bounds | null;
  /** false: zoom nhỏ, bỏ nhãn frame và chi tiết vỏ máy. */
  detail?: boolean;
}>();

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

const NAV = {
  padding: 20,
  logoSize: 32,
  brandGap: 12,
  linksX: 280,
  linkGap: 34,
  linkMinWidth: 24, // chữ bị xoá trống vẫn còn chỗ để bấm sửa lại
  linksMinWidth: 720,
  buttonMinWidth: 100,
  buttonPaddingX: 20,
  buttonHeight: 40,
  buttonRadius: 8,
  logoRadius: 6,
} as const;
const NAV_MEASURE_WIDTH = 4000;
const NAV_BRAND_FONT_BOOST = 4;

const groupRef = ref<VueKonvaRef<Konva.Group> | null>(null);
const boxRef = ref<VueKonvaRef<Konva.Rect> | null>(null);
let activeTween: Konva.Tween | null = null;
let pendingGlide: {
  fromX: number;
  fromY: number;
  fromR: number;
  toX: number;
  toY: number;
  toR: number;
} | null = null;

const REMOTE_GLIDE_SECONDS = 0.14;
const REMOTE_GLIDE_MIN_PX = 0.75;
const REMOTE_GLIDE_MIN_DEG = 0.5;

function stopTween() {
  if (!activeTween) return;
  activeTween.destroy();
  activeTween = null;
}

// Khung Transformer/marquee chỉ tính theo rect nền, không tính nhãn frame nằm ngoài khối.
onMounted(() => {
  const group = groupRef.value?.getNode();
  const box = boxRef.value?.getNode();
  if (!group) return;
  // Gắn thẳng vào Konva: dùng @dragstart trên v-group thì bản dev cảnh báo ở từng khối, từng lần vẽ lại.
  group.on("dragstart", stopTween);
  if (!box) return;
  group.getClientRect = (config) => box.getClientRect(config);
  installFastDraw(
    group,
    box,
    () => fastMode.value,
    () => props.clipArea
  );
  group.getLayer()?.batchDraw();
});

onBeforeUnmount(() => {
  pendingGlide = null;
  stopTween();
});

function shortestAngleDelta(fromDeg: number, toDeg: number): number {
  return ((((toDeg - fromDeg) % 360) + 540) % 360) - 180;
}

// Chụp vị trí đang hiển thị trước khi vue-konva ghi đè prop để chỉ glide khi khối thực sự nhảy do đồng bộ/peer.
watch(
  () => [props.node.x, props.node.y, props.node.rotation] as const,
  ([toX, toY, toR]) => {
    const group = groupRef.value?.getNode();
    if (!group || group.isDragging() || props.instant) {
      if (props.instant) stopTween();
      pendingGlide = null;
      return;
    }
    const fromX = group.x();
    const fromY = group.y();
    const fromR = group.rotation();
    const deltaR = shortestAngleDelta(fromR, toR);
    if (
      Math.hypot(toX - fromX, toY - fromY) < REMOTE_GLIDE_MIN_PX &&
      Math.abs(deltaR) < REMOTE_GLIDE_MIN_DEG
    ) {
      pendingGlide = null;
      return;
    }
    stopTween();
    pendingGlide = { fromX, fromY, fromR, toX, toY, toR: fromR + deltaR };
  },
  { flush: "pre" }
);

watch(
  () => [props.node.x, props.node.y, props.node.rotation] as const,
  ([, , finalR]) => {
    const glide = pendingGlide;
    pendingGlide = null;
    if (!glide) return;
    const group = groupRef.value?.getNode();
    if (!group || group.isDragging()) return;
    group.position({ x: glide.fromX, y: glide.fromY });
    group.rotation(glide.fromR);
    activeTween = new Konva.Tween({
      node: group,
      duration: REMOTE_GLIDE_SECONDS,
      easing: Konva.Easings.EaseOut,
      x: glide.toX,
      y: glide.toY,
      rotation: glide.toR,
      onFinish: () => {
        group.rotation(finalR);
        stopTween();
      },
    });
    activeTween.play();
  },
  { flush: "post" }
);

const fastMode = computed(() => fastModeOf(props.node));

const groupConfig = computed(() => ({
  id: props.node.id,
  name: "node",
  x: props.node.x,
  y: props.node.y,
  rotation: props.node.rotation,
  visible: props.node.visible,
  opacity: props.node.style.opacity,
  draggable: props.draggable && !props.node.locked,
  clipFunc: props.clipFunc,
  listening: !props.sealed,
}));

const isTextKind = computed(() => props.node.kind === "text");
const isButton = computed(() => props.node.kind === "button");
const isShape = computed(() => props.node.kind === "ellipse" || isPolygonKind(props.node.kind));
const entity = computed(() => (isEntity(props.node) ? readEntity(props.node.text) : null));
const label = computed(() => (entity.value ? "" : nodeText(props.node)));

const entityConfig = computed(() => {
  const data = entity.value;
  if (!data) return null;
  const { width, height, style } = props.node;
  return {
    width,
    height,
    listening: false,
    perfectDrawEnabled: false,
    sceneFunc: (ctx: Context) =>
      drawEntity(ctx._context, data, { x: 0, y: 0, width, height }, style),
  };
});

/** Thuộc tính chung của chữ sửa được: trình sửa chữ tìm Konva.Text theo tên và fieldIndex. */
const textField = (fieldIndex: number) => ({
  name: TEXT_FIELD_NAME,
  fieldIndex,
  visible: props.editingField !== fieldIndex,
});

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

function drawEllipse(ctx: Context, shape: Shape) {
  const rx = shape.width() / 2;
  const ry = shape.height() / 2;
  ctx.beginPath();
  ctx.ellipse(rx, ry, rx, ry, 0, 0, Math.PI * 2);
  ctx.closePath();
  ctx.fillStrokeShape(shape);
}

/** Khối mảnh có nét đứt: vẽ một nét ở giữa, vì hai cạnh của rect sẽ lấp kín khoảng hở. */
function drawDashedLine(ctx: Context, shape: Shape) {
  const horizontal = shape.width() >= shape.height();
  ctx.beginPath();
  if (horizontal) {
    ctx.moveTo(0, shape.height() / 2);
    ctx.lineTo(shape.width(), shape.height() / 2);
  } else {
    ctx.moveTo(shape.width() / 2, 0);
    ctx.lineTo(shape.width() / 2, shape.height());
  }
  ctx.strokeShape(shape);
}

const device = computed(() => readDevice(props.node));
const deviceParts = computed(() => {
  if (!device.value) return [];
  const { width, height } = props.node;
  const shapes = deviceShapes(device.value, width, height).filter(
    ({ type }) => props.detail !== false || type === "rect" || type === "line"
  );
  return shapes.map(({ type, config }) => ({
    is: `v-${type}`,
    config: { ...config, listening: false, perfectDrawEnabled: false },
  }));
});

/** Tam giác, thoi, lục giác, sao: tô, viền và vùng bấm đều theo các đỉnh. */
function drawPolygon(ctx: Context, shape: Shape) {
  const kind = props.node.kind;
  if (!isPolygonKind(kind)) return;
  ctx.beginPath();
  for (const [x, y] of outlinePoints(kind, shape.width(), shape.height())) ctx.lineTo(x, y);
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

  const isEllipse = isEllipseShape(props.node);
  const isDashedLine = Boolean(dash) && Math.min(width, height) <= MAX_LINE_THICKNESS;

  return {
    width,
    height,
    sceneFunc: isEllipse
      ? drawEllipse
      : isPolygonKind(props.node.kind)
        ? drawPolygon
        : isDashedLine
          ? drawDashedLine
          : undefined,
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

const ROOMY_LINE_HEIGHT = 1.25;

const textConfig = computed(() => {
  const { width, height, style } = props.node;
  const centered = isButton.value || isShape.value;
  const full = isTextKind.value || centered;
  const shouldWrap = style.wordWrap ?? isTextKind.value;

  // Chữ nhiều dòng được giãn ra cho dễ đọc, chỉ khi khung đủ cao để không mất dòng nào.
  const lines = label.value.split("\n").length;
  const roomy = lines > 1 && height >= lines * (style.fontSize ?? 14) * ROOMY_LINE_HEIGHT;

  return {
    ...textField(0),
    lineHeight: roomy ? ROOMY_LINE_HEIGHT : 1,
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
// Khối chữ/nút/ô nhập luôn có Konva.Text, kể cả khi rỗng, để double-click gõ lại được.
const hasTextField = computed(
  () =>
    Boolean(label.value) || isShape.value || ["text", "button", "input"].includes(props.node.kind)
);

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
  const fields = parseNavbarText(label.value);
  const buttonIndex = fields.length - 1;
  const measureWidth = (text: string, fontStyle: string) =>
    text
      ? measureTextBounds({
          text,
          width: NAV_MEASURE_WIDTH,
          height,
          fontFamily: typographyStyle.value.fontFamily,
          fontSize: style.fontSize,
          fontStyle,
          wrap: "none",
          ellipsis: false,
        }).width
      : 0;
  const buttonWidth = Math.max(
    NAV.buttonMinWidth,
    measureWidth(fields[buttonIndex], "bold") + NAV.buttonPaddingX * 2
  );
  const buttonX = width - NAV.padding - buttonWidth;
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
  const links = fields.slice(1, buttonIndex).map((text, i) => {
    const linkWidth = Math.max(
      NAV.linkMinWidth,
      Math.ceil(measureWidth(text, typographyStyle.value.fontStyle)) + 1
    );
    const config = {
      ...textBox,
      ...textField(i + 1),
      text,
      x: linkX,
      width: linkWidth,
      wrap: "none",
      fontSize: style.fontSize,
      fill: textColor,
    };
    linkX += linkWidth + NAV.linkGap;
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
      ...textField(0),
      text: fields[0],
      x: NAV.padding + NAV.logoSize + NAV.brandGap,
      fontSize: style.fontSize + NAV_BRAND_FONT_BOOST,
      fontStyle: brandFontStyle,
      fill: textColor,
    },
    // Liên kết không đủ chỗ thì ẩn, để không đè lên nút.
    links: width >= NAV.linksMinWidth ? links.filter((link) => link.x + link.width <= buttonX) : [],
    button: {
      x: buttonX,
      y: (height - NAV.buttonHeight) / 2,
      width: buttonWidth,
      height: NAV.buttonHeight,
      cornerRadius: NAV.buttonRadius,
      fill: NODE_COLORS.primary,
      listening: false,
      perfectDrawEnabled: false,
    },
    buttonLabel: {
      ...textField(buttonIndex),
      text: fields[buttonIndex],
      x: buttonX,
      y: (height - NAV.buttonHeight) / 2,
      width: buttonWidth,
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
  name: "frame-label",
  text: `${props.node.name} (${Math.round(props.node.width)} × ${Math.round(props.node.height)})`,
  y: FRAME_LABEL_OFFSET_Y,
  fontSize: FRAME_LABEL_FONT_SIZE,
  fill: CANVAS_COLORS.label,
  listening: true,
  visible: props.editingField !== 0 && props.detail !== false,
  perfectDrawEnabled: false,
}));

const imageAssets = useImageAssets();
const picture = computed(() => {
  const { kind, assetRef } = props.node;
  return kind === "image" && assetRef ? (imageAssets?.get(assetRef) ?? null) : null;
});
const pictureConfig = computed(() => {
  const image = picture.value;
  if (!image) return null;
  const { width, height, style } = props.node;
  return {
    image,
    width,
    height,
    crop: coverCrop(image, { width, height }),
    cornerRadius: style.borderRadius,
    stroke: style.stroke ?? undefined,
    strokeWidth: style.strokeWidth,
    strokeScaleEnabled: false,
    listening: false,
    perfectDrawEnabled: false,
  };
});

// Chưa có ảnh (hoặc máy này thiếu tệp): khung kèm hai đường chéo.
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
      <!-- Frame thiết bị: hộp trong suốt chỉ để bắt chuột, hình vỏ máy vẽ đè lên. -->
      <v-rect
        ref="boxRef"
        :config="device ? { ...boxConfig, fill: 'transparent', strokeEnabled: false } : boxConfig"
      />
      <component
        :is="part.is"
        v-for="(part, index) in deviceParts"
        :key="index"
        :config="part.config"
      />
      <v-text v-if="node.kind === 'frame'" :config="frameLabelConfig" />
      <template v-else-if="node.kind === 'navbar'">
        <v-rect :config="navbarParts.logo" />
        <v-text :config="navbarParts.brand" />
        <v-text v-for="link in navbarParts.links" :key="link.fieldIndex" :config="link" />
        <v-rect :config="navbarParts.button" />
        <v-text :config="navbarParts.buttonLabel" />
        <v-line v-if="node.style.strokeWidth > 0" :config="navbarParts.divider" />
      </template>
      <template v-else-if="node.kind === 'image'">
        <v-image v-if="pictureConfig" :config="pictureConfig" />
        <template v-else>
          <v-line v-for="(line, index) in imageDiagonalConfigs" :key="index" :config="line" />
        </template>
      </template>
      <template v-else>
        <v-shape v-if="entityConfig" :config="entityConfig" />
        <v-rect v-if="textBoxConfig && editingField == null" :config="textBoxConfig" />
        <v-text v-if="hasTextField" :config="textConfig" />
      </template>
    </v-group>
  </v-group>
</template>
