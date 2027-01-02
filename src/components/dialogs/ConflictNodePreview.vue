<script setup lang="ts">
import { entitySummary, isEntity } from "../../lib/canvas/entity";
import { computed, type CSSProperties } from "vue";
import { EyeOff, Image as ImageIcon, Trash2 } from "lucide-vue-next";
import type { GradientDirection, ShadowDirection, ShapeNode } from "@fsd/contract";
import { nodeBounds, unionBounds, type BoxBounds } from "../../lib/canvas/frame";
import { isEllipseShape, isPolygonKind, outlinePoints } from "../../lib/canvas/shapes";
import { NODE_COLORS } from "../../lib/canvas/tokens";

const TEXT_PADDING = 12;

const props = withDefaults(
  defineProps<{
    node: ShapeNode | null;
    nodes?: readonly ShapeNode[];
    deleted?: boolean;
    emptyLabel?: string;
    maxWidth?: number;
    maxHeight?: number;
    maxScale?: number;
    scaleRefWidth?: number;
    scaleRefHeight?: number;
    scaleRefMinX?: number;
    scaleRefMinY?: number;
    showCoords?: boolean;
  }>(),
  {
    nodes: undefined,
    deleted: false,
    emptyLabel: "Đã xóa khối này",
    maxWidth: 220,
    maxHeight: 84,
    maxScale: 1,
    scaleRefWidth: undefined,
    scaleRefHeight: undefined,
    scaleRefMinX: undefined,
    scaleRefMinY: undefined,
    showCoords: false,
  }
);

const GRADIENT_DEG: Record<GradientDirection, string> = {
  south: "180deg",
  north: "0deg",
  east: "90deg",
  west: "270deg",
};

const SHADOW_CSS: Record<ShadowDirection, string> = {
  "bottom-right": "3px 3px 6px rgba(9,9,11,0.18)",
  bottom: "0 3px 6px rgba(9,9,11,0.18)",
  "bottom-left": "-3px 3px 6px rgba(9,9,11,0.18)",
  right: "3px 0 6px rgba(9,9,11,0.18)",
  left: "-3px 0 6px rgba(9,9,11,0.18)",
  "top-right": "3px -3px 6px rgba(9,9,11,0.18)",
  top: "0 -3px 6px rgba(9,9,11,0.18)",
  "top-left": "-3px -3px 6px rgba(9,9,11,0.18)",
};

const DEFAULT_PREVIEW_BOUNDS: BoxBounds = {
  left: 0,
  top: 0,
  right: 120,
  bottom: 60,
  width: 120,
  height: 60,
};

function measureNodeBounds(node: ShapeNode): BoxBounds {
  const b = nodeBounds(node);
  return {
    ...b,
    width: Math.max(1, b.right - b.left),
    height: Math.max(1, b.bottom - b.top),
  };
}

function getBackgroundStyle(node: ShapeNode): string {
  const style = node.style;
  if (!style) return "transparent";
  const baseFill = style.fill?.trim();
  if (style.gradientEnabled && baseFill) {
    const dir = GRADIENT_DEG[style.gradientDirection ?? "south"] ?? "180deg";
    return `linear-gradient(${dir}, ${baseFill}, ${style.gradientColor?.trim() || "#E4E4E7"})`;
  }
  if (baseFill) return baseFill;
  if (node.kind === "button") return NODE_COLORS.primary;
  if (node.kind === "frame" || node.kind === "input" || node.kind === "navbar") {
    return NODE_COLORS.background;
  }
  return "transparent";
}

function getDisplayText(node: ShapeNode, allowEmptyPlaceholder: boolean): string {
  if (isEntity(node)) return entitySummary(node.text ?? "");
  // `text` của frame là kiểu thiết bị (`device:…`), không phải chữ người dùng gõ.
  if (node.kind !== "frame" && typeof node.text === "string" && node.text.trim()) {
    return node.text.trim();
  }
  if (node.kind === "button") return node.name || "Button";
  if (node.kind === "input") return "Input";
  if (node.kind === "text" && allowEmptyPlaceholder) return "Văn bản trống";
  return "";
}

function getNodeVisualStyle(
  node: ShapeNode,
  scaleValue: number,
  displayW: number,
  displayH: number,
  inComposite: boolean
): CSSProperties {
  const s = node.style;
  const isText = node.kind === "text";
  const isButton = node.kind === "button";
  const isNavbar = node.kind === "navbar";
  const strokeWidth = Math.max(0, s.strokeWidth ?? 0);
  const hasKonvaStroke = !isNavbar && strokeWidth > 0;
  const strokeColor = hasKonvaStroke ? s.stroke?.trim() || NODE_COLORS.border : "";
  const scaledStroke =
    strokeColor && strokeWidth > 0 ? Math.max(0.75, Math.min(strokeWidth * scaleValue, 4)) : 0;
  const radius = isEllipseShape(node) ? "50%" : `${Math.max(0, s.borderRadius * scaleValue)}px`;

  // Match Konva Group transform order in NodeView.vue: rotate around top-left (0, 0), then flip.
  const transforms: string[] = [];
  if (node.rotation) transforms.push(`rotate(${node.rotation}deg)`);
  if (s.flipH || s.flipV) {
    transforms.push(`translate(${s.flipH ? displayW : 0}px, ${s.flipV ? displayH : 0}px)`);
    transforms.push(`scale(${s.flipH ? -1 : 1}, ${s.flipV ? -1 : 1})`);
  }

  const opacity = typeof s.opacity === "number" ? Math.max(0, Math.min(1, s.opacity)) : 1;
  const bg = getBackgroundStyle(node);
  const shouldWrap = s.wordWrap ?? isText;
  const align = s.textAlign ?? (isButton ? "center" : "left");
  const verticalAlign = s.verticalAlign ?? (isText ? "top" : "middle");
  const rawFontSize = (s.fontSize || 14) * scaleValue;
  const fontSize = inComposite ? Math.max(2, rawFontSize) : Math.max(10, Math.min(22, rawFontSize));
  const padX = isText || isButton ? 0 : TEXT_PADDING * scaleValue;

  const showFallbackBorder = !inComposite && !scaledStroke && bg === "transparent";

  return {
    width: `${displayW}px`,
    height: `${displayH}px`,
    background: bg,
    border:
      scaledStroke > 0
        ? `${scaledStroke}px ${s.strokeStyle ?? "solid"} ${strokeColor}`
        : showFallbackBorder
          ? "1px dashed var(--border-strong)"
          : "none",
    borderRadius: radius,
    clipPath: isPolygonKind(node.kind)
      ? `polygon(${outlinePoints(node.kind, 100, 100)
          .map(([x, y]) => `${x}% ${y}%`)
          .join(", ")})`
      : undefined,
    boxShadow: s.shadow ? SHADOW_CSS[s.shadowDirection ?? "bottom-right"] : "none",
    opacity: node.visible ? opacity : Math.min(opacity, 0.35),
    transformOrigin: "0 0",
    transform: transforms.length > 0 ? transforms.join(" ") : undefined,
    color: s.color?.trim() || (isButton ? NODE_COLORS.onPrimary : NODE_COLORS.text),
    fontFamily: s.fontFamily || "Inter, system-ui, sans-serif",
    fontSize: `${fontSize}px`,
    lineHeight: 1.2,
    fontWeight: s.fontBold ? 700 : isButton ? 600 : 400,
    fontStyle: s.fontItalic ? "italic" : "normal",
    textDecoration:
      [s.textUnderline ? "underline" : "", s.textStrikethrough ? "line-through" : ""]
        .filter(Boolean)
        .join(" ") || "none",
    display: "flex",
    justifyContent: align === "center" ? "center" : align === "right" ? "flex-end" : "flex-start",
    alignItems:
      verticalAlign === "middle"
        ? "center"
        : verticalAlign === "bottom"
          ? "flex-end"
          : "flex-start",
    textAlign: align,
    whiteSpace: shouldWrap ? "pre-wrap" : "nowrap",
    paddingLeft: `${padX}px`,
    paddingRight: `${padX}px`,
    boxSizing: "border-box",
  };
}

const isComposite = computed(() => Array.isArray(props.nodes) && props.nodes.length > 1);

const sortedGroupNodes = computed<ShapeNode[]>(() => {
  if (!props.nodes || props.nodes.length === 0) return [];
  return [...props.nodes].sort((a, b) => a.zIndex - b.zIndex || a.id.localeCompare(b.id));
});

const groupBounds = computed<BoxBounds>(() =>
  unionBounds(sortedGroupNodes.value, DEFAULT_PREVIEW_BOUNDS)
);

const groupScale = computed(() => {
  const refW = Math.max(groupBounds.value.width, props.scaleRefWidth ?? 0, 1);
  const refH = Math.max(groupBounds.value.height, props.scaleRefHeight ?? 0, 1);
  return Math.min(props.maxWidth / refW, props.maxHeight / refH, props.maxScale);
});

const groupOriginX = computed(() =>
  typeof props.scaleRefMinX === "number" ? props.scaleRefMinX : groupBounds.value.left
);
const groupOriginY = computed(() =>
  typeof props.scaleRefMinY === "number" ? props.scaleRefMinY : groupBounds.value.top
);

const groupStageStyle = computed<CSSProperties>(() => {
  const refW = Math.max(groupBounds.value.width, props.scaleRefWidth ?? 0, 1);
  const refH = Math.max(groupBounds.value.height, props.scaleRefHeight ?? 0, 1);
  return {
    width: `${Math.max(1, refW * groupScale.value)}px`,
    height: `${Math.max(1, refH * groupScale.value)}px`,
  };
});

function getCompositeChildStyle(node: ShapeNode, layerIndex: number): CSSProperties {
  const s = groupScale.value;
  const w = Math.max(1, node.width || 1);
  const h = Math.max(1, node.height || 1);
  const displayW = Math.max(1, w * s);
  const displayH = Math.max(1, h * s);
  const left = (node.x - groupOriginX.value) * s;
  const top = (node.y - groupOriginY.value) * s;
  return {
    ...getNodeVisualStyle(node, s, displayW, displayH, true),
    position: "absolute",
    left: `${left}px`,
    top: `${top}px`,
    zIndex: layerIndex + 1,
  };
}

const singleDisplayNode = computed<ShapeNode | null>(() => {
  if (props.nodes && props.nodes.length === 1) return props.nodes[0];
  return props.node;
});

const singleBounds = computed<BoxBounds>(() =>
  singleDisplayNode.value ? measureNodeBounds(singleDisplayNode.value) : DEFAULT_PREVIEW_BOUNDS
);

const rawW = computed(() => Math.max(1, singleDisplayNode.value?.width ?? 120));
const rawH = computed(() => Math.max(1, singleDisplayNode.value?.height ?? 60));

const scale = computed(() => {
  const refW = Math.max(singleBounds.value.width, props.scaleRefWidth ?? 0, 1);
  const refH = Math.max(singleBounds.value.height, props.scaleRefHeight ?? 0, 1);
  return Math.min(props.maxWidth / refW, props.maxHeight / refH, props.maxScale);
});

const displayW = computed(() => Math.max(2, rawW.value * scale.value));
const displayH = computed(() => Math.max(2, rawH.value * scale.value));

const singleStageStyle = computed<CSSProperties>(() => ({
  width: `${Math.max(2, singleBounds.value.width * scale.value)}px`,
  height: `${Math.max(2, singleBounds.value.height * scale.value)}px`,
}));

const shapeStyle = computed<CSSProperties>(() => {
  const node = singleDisplayNode.value;
  if (!node) return {};
  const b = singleBounds.value;
  const s = scale.value;
  return {
    ...getNodeVisualStyle(node, s, displayW.value, displayH.value, false),
    position: "absolute",
    left: `${(node.x - b.left) * s}px`,
    top: `${(node.y - b.top) * s}px`,
  };
});

const displayText = computed(() =>
  singleDisplayNode.value ? getDisplayText(singleDisplayNode.value, true) : ""
);

const coordsLabel = computed(() => {
  if (isComposite.value) {
    const b = groupBounds.value;
    return `(${Math.round(b.left)}, ${Math.round(b.top)}) · ${Math.round(b.width)}×${Math.round(b.height)}px`;
  }
  if (!singleDisplayNode.value) return "";
  const x = Math.round(singleDisplayNode.value.x);
  const y = Math.round(singleDisplayNode.value.y);
  const w = Math.round(singleDisplayNode.value.width);
  const h = Math.round(singleDisplayNode.value.height);
  const rot = singleDisplayNode.value.rotation
    ? ` · ${Math.round(singleDisplayNode.value.rotation)}°`
    : "";
  return `(${x}, ${y}) · ${w}×${h}px${rot}`;
});

const groupHiddenCount = computed(() => sortedGroupNodes.value.filter((n) => !n.visible).length);
</script>

<template>
  <div
    class="preview-grid relative flex w-full flex-col items-center justify-center overflow-hidden rounded-lg px-3 py-3"
    :class="isComposite ? 'min-h-[124px]' : 'min-h-[96px]'"
  >
    <!-- Deleted state -->
    <div
      v-if="deleted"
      class="flex items-center gap-1.5 rounded-md border border-dashed border-[var(--border-strong)] bg-[var(--bg-elevated)]/85 px-2.5 py-1.5 text-[var(--text-secondary)]"
    >
      <Trash2 class="h-3.5 w-3.5 shrink-0 text-[var(--danger)]/80" aria-hidden="true" />
      <span class="text-[11.5px] font-medium">{{ emptyLabel }}</span>
    </div>

    <!-- Composite frame/group preview -->
    <template v-else-if="isComposite">
      <div class="relative shrink-0" :style="groupStageStyle">
        <div
          v-for="(child, layerIndex) in sortedGroupNodes"
          :key="child.id"
          class="overflow-hidden"
          :style="getCompositeChildStyle(child, layerIndex)"
        >
          <template v-if="child.kind === 'image'">
            <div class="flex h-full w-full items-center justify-center opacity-70">
              <ImageIcon class="h-3.5 w-3.5 max-h-[70%] max-w-[70%]" aria-hidden="true" />
            </div>
          </template>
          <template v-else-if="child.kind === 'navbar'">
            <div class="flex h-full w-full items-center justify-between gap-1 px-0.5">
              <span class="h-1.5 w-1.5 shrink-0 rounded-sm bg-current opacity-70" />
              <span class="flex-1 truncate opacity-80">
                {{ getDisplayText(child, false) || child.name }}
              </span>
              <span class="h-1.5 w-3 shrink-0 rounded-sm bg-current opacity-85" />
            </div>
          </template>
          <span
            v-else-if="getDisplayText(child, false)"
            class="max-w-full overflow-hidden break-words"
          >
            {{ getDisplayText(child, false) }}
          </span>
        </div>
      </div>

      <span
        v-if="groupHiddenCount === sortedGroupNodes.length"
        class="mt-1.5 inline-flex items-center gap-1 rounded bg-[var(--bg-elevated)]/90 px-1.5 py-0.5 text-[10px] font-medium text-[var(--text-secondary)]"
      >
        <EyeOff class="h-3 w-3" aria-hidden="true" />
        Đang ẩn
      </span>

      <span
        v-if="showCoords"
        class="mt-1.5 rounded bg-[var(--bg-elevated)]/90 px-1.5 py-0.5 font-mono text-[10px] text-[var(--text-secondary)]"
      >
        {{ coordsLabel }}
      </span>
    </template>

    <!-- Single node preview -->
    <template v-else-if="singleDisplayNode">
      <div class="relative flex max-w-full items-center justify-center">
        <span
          v-if="singleDisplayNode.kind === 'frame'"
          class="absolute -top-4 left-0 max-w-full truncate text-[9.5px] font-medium text-[var(--text-secondary)]"
        >
          {{ singleDisplayNode.name }}
        </span>

        <div class="relative shrink-0" :style="singleStageStyle">
          <div class="overflow-hidden transition-all duration-150" :style="shapeStyle">
            <template v-if="singleDisplayNode.kind === 'image'">
              <div class="flex h-full w-full items-center justify-center opacity-70">
                <ImageIcon class="h-5 w-5" aria-hidden="true" />
              </div>
            </template>
            <template v-else-if="singleDisplayNode.kind === 'navbar'">
              <div class="flex h-full w-full items-center justify-between gap-2 px-1">
                <span class="h-2.5 w-2.5 shrink-0 rounded-sm bg-current opacity-70" />
                <span class="flex-1 truncate text-[10px] opacity-80">
                  {{ displayText || singleDisplayNode.name }}
                </span>
                <span class="h-2.5 w-6 shrink-0 rounded-sm bg-current opacity-85" />
              </div>
            </template>
            <span
              v-else-if="displayText"
              class="line-clamp-3 max-w-full break-words"
              :class="{
                'italic opacity-60':
                  !singleDisplayNode.text?.trim() && singleDisplayNode.kind === 'text',
              }"
            >
              {{ displayText }}
            </span>
          </div>
        </div>
      </div>

      <span
        v-if="!singleDisplayNode.visible"
        class="mt-1.5 inline-flex items-center gap-1 rounded bg-[var(--bg-elevated)]/90 px-1.5 py-0.5 text-[10px] font-medium text-[var(--text-secondary)]"
      >
        <EyeOff class="h-3 w-3" aria-hidden="true" />
        Đang ẩn
      </span>

      <span
        v-if="showCoords"
        class="mt-1.5 rounded bg-[var(--bg-elevated)]/90 px-1.5 py-0.5 font-mono text-[10px] text-[var(--text-secondary)]"
      >
        {{ coordsLabel }}
      </span>
    </template>
  </div>
</template>

<style scoped>
.preview-grid {
  background-color: var(--bg-canvas);
  background-image: radial-gradient(
    color-mix(in srgb, var(--border-strong) 34%, transparent) 1px,
    transparent 1px
  );
  background-size: 12px 12px;
}
</style>
