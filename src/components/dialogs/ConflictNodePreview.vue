<script setup lang="ts">
import { computed, type CSSProperties } from "vue";
import { EyeOff, Image as ImageIcon, Trash2 } from "lucide-vue-next";
import type { GradientDirection, ShadowDirection, ShapeNode } from "@drawteam/contract";
import { ELLIPSE_RADIUS, MAX_LINE_THICKNESS, NODE_COLORS } from "../../lib/canvas/tokens";

const props = withDefaults(
  defineProps<{
    node: ShapeNode | null;
    deleted?: boolean;
    maxWidth?: number;
    maxHeight?: number;
    scaleRefWidth?: number;
    scaleRefHeight?: number;
    showCoords?: boolean;
  }>(),
  {
    deleted: false,
    maxWidth: 220,
    maxHeight: 84,
    scaleRefWidth: undefined,
    scaleRefHeight: undefined,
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

const rawW = computed(() => Math.max(1, props.node?.width ?? 120));
const rawH = computed(() => Math.max(1, props.node?.height ?? 60));

const scale = computed(() => {
  const refW = Math.max(rawW.value, props.scaleRefWidth ?? 0, 1);
  const refH = Math.max(rawH.value, props.scaleRefHeight ?? 0, 1);
  return Math.min(props.maxWidth / refW, props.maxHeight / refH, 1);
});

const isThinLine = computed(
  () =>
    Boolean(props.node) &&
    props.node!.kind === "rect" &&
    (rawW.value <= MAX_LINE_THICKNESS || rawH.value <= MAX_LINE_THICKNESS)
);

const displayW = computed(() => {
  if (isThinLine.value && rawW.value <= MAX_LINE_THICKNESS) {
    return Math.max(2, Math.round(rawW.value * scale.value));
  }
  return Math.max(props.node?.kind === "text" ? 48 : 28, Math.round(rawW.value * scale.value));
});

const displayH = computed(() => {
  if (isThinLine.value && rawH.value <= MAX_LINE_THICKNESS) {
    return Math.max(2, Math.round(rawH.value * scale.value));
  }
  return Math.max(props.node?.kind === "text" ? 22 : 18, Math.round(rawH.value * scale.value));
});

const backgroundStyle = computed<string>(() => {
  const style = props.node?.style;
  if (!style) return "transparent";
  const baseFill = style.fill?.trim();
  if (style.gradientEnabled && style.gradientColor?.trim()) {
    const dir = GRADIENT_DEG[style.gradientDirection ?? "south"] ?? "180deg";
    return `linear-gradient(${dir}, ${baseFill || NODE_COLORS.muted}, ${style.gradientColor.trim()})`;
  }
  if (baseFill) return baseFill;
  if (props.node?.kind === "text") return style.textBgColor?.trim() || "transparent";
  if (props.node?.kind === "button") return NODE_COLORS.primary;
  if (
    props.node?.kind === "frame" ||
    props.node?.kind === "input" ||
    props.node?.kind === "navbar"
  ) {
    return NODE_COLORS.background;
  }
  return "transparent";
});

const shapeStyle = computed<CSSProperties>(() => {
  const node = props.node;
  if (!node) return {};
  const s = node.style;
  const strokeWidth = Math.max(0, s.strokeWidth ?? 0);
  const strokeColor =
    node.kind === "text"
      ? s.textBorderColor?.trim() || ""
      : s.stroke?.trim() ||
        (node.kind === "frame" || node.kind === "input" ? NODE_COLORS.border : "");
  const scaledStroke =
    strokeColor && strokeWidth > 0 ? Math.max(1, Math.min(strokeWidth * scale.value, 4)) : 0;
  const radius =
    s.borderRadius >= ELLIPSE_RADIUS
      ? "9999px"
      : `${Math.max(0, Math.round(s.borderRadius * scale.value))}px`;
  const transforms: string[] = [];
  if (node.rotation) transforms.push(`rotate(${Math.round(node.rotation)}deg)`);
  if (s.flipH) transforms.push("scaleX(-1)");
  if (s.flipV) transforms.push("scaleY(-1)");

  const opacity = typeof s.opacity === "number" ? Math.max(0, Math.min(1, s.opacity)) : 1;

  return {
    width: `${displayW.value}px`,
    height: `${displayH.value}px`,
    background: backgroundStyle.value,
    border:
      scaledStroke > 0
        ? `${scaledStroke}px ${s.strokeStyle ?? "solid"} ${strokeColor}`
        : backgroundStyle.value === "transparent"
          ? "1px dashed var(--border-strong)"
          : "none",
    borderRadius: radius,
    boxShadow: s.shadow ? SHADOW_CSS[s.shadowDirection ?? "bottom-right"] : "none",
    opacity: node.visible ? opacity : Math.min(opacity, 0.35),
    transform: transforms.length > 0 ? transforms.join(" ") : undefined,
    color: s.color?.trim() || (node.kind === "button" ? NODE_COLORS.onPrimary : NODE_COLORS.text),
    fontFamily: s.fontFamily || undefined,
    fontSize: `${Math.max(10, Math.min(22, Math.round((s.fontSize || 14) * Math.max(scale.value, 0.58))))}px`,
    fontWeight: s.fontBold ? 700 : node.kind === "button" ? 600 : 400,
    fontStyle: s.fontItalic ? "italic" : "normal",
    textDecoration:
      [s.textUnderline ? "underline" : "", s.textStrikethrough ? "line-through" : ""]
        .filter(Boolean)
        .join(" ") || "none",
    justifyContent:
      s.textAlign === "left" ? "flex-start" : s.textAlign === "right" ? "flex-end" : "center",
    alignItems:
      s.verticalAlign === "top"
        ? "flex-start"
        : s.verticalAlign === "bottom"
          ? "flex-end"
          : "center",
    textAlign: s.textAlign ?? (node.kind === "button" ? "center" : "left"),
  };
});

const displayText = computed(() => {
  const node = props.node;
  if (!node) return "";
  if (typeof node.text === "string" && node.text.trim()) return node.text.trim();
  if (node.kind === "button") return node.name || "Button";
  if (node.kind === "input") return "Input";
  if (node.kind === "text") return "Văn bản trống";
  return "";
});

const coordsLabel = computed(() => {
  if (!props.node) return "";
  const x = Math.round(props.node.x);
  const y = Math.round(props.node.y);
  const w = Math.round(props.node.width);
  const h = Math.round(props.node.height);
  const rot = props.node.rotation ? ` · ${Math.round(props.node.rotation)}°` : "";
  return `(${x}, ${y}) · ${w}×${h}px${rot}`;
});
</script>

<template>
  <div
    class="preview-grid relative flex min-h-[104px] w-full flex-col items-center justify-center overflow-hidden rounded-lg border border-[var(--border-default)] px-3 py-3"
  >
    <!-- Deleted state -->
    <div
      v-if="deleted"
      class="flex flex-col items-center gap-1 rounded-lg border border-dashed border-[var(--danger)]/50 bg-[var(--danger-soft)]/60 px-3 py-2 text-[var(--danger)]"
    >
      <Trash2 class="h-4 w-4" aria-hidden="true" />
      <span class="text-[11px] font-semibold">Đã xóa khối này</span>
    </div>

    <!-- Node preview -->
    <template v-else-if="node">
      <div class="relative flex max-w-full items-center justify-center">
        <span
          v-if="node.kind === 'frame'"
          class="absolute -top-4 left-0 max-w-full truncate text-[9.5px] font-medium text-[var(--text-secondary)]"
        >
          {{ node.name }}
        </span>

        <div
          class="flex max-w-full shrink-0 overflow-hidden px-1.5 py-0.5 leading-tight transition-all duration-150"
          :style="shapeStyle"
        >
          <template v-if="node.kind === 'image'">
            <div class="flex h-full w-full items-center justify-center opacity-70">
              <ImageIcon class="h-5 w-5" aria-hidden="true" />
            </div>
          </template>
          <template v-else-if="node.kind === 'navbar'">
            <div class="flex h-full w-full items-center justify-between gap-2 px-1">
              <span class="h-2.5 w-2.5 shrink-0 rounded-sm bg-current opacity-70" />
              <span class="flex-1 truncate text-[10px] opacity-80">
                {{ displayText || node.name }}
              </span>
              <span class="h-2.5 w-6 shrink-0 rounded-sm bg-current opacity-85" />
            </div>
          </template>
          <span
            v-else-if="displayText"
            class="line-clamp-3 max-w-full break-words"
            :class="{ 'italic opacity-60': !node.text?.trim() && node.kind === 'text' }"
          >
            {{ displayText }}
          </span>
        </div>
      </div>

      <span
        v-if="!node.visible"
        class="mt-1.5 inline-flex items-center gap-1 rounded bg-[var(--bg-elevated)]/90 px-1.5 py-0.5 text-[10px] font-medium text-[var(--text-secondary)] shadow-sm"
      >
        <EyeOff class="h-3 w-3" aria-hidden="true" />
        Đang ẩn
      </span>

      <span
        v-if="showCoords"
        class="mt-1.5 rounded border border-[var(--border-default)] bg-[var(--bg-elevated)]/90 px-1.5 py-0.5 font-mono text-[10px] text-[var(--text-secondary)]"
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
    color-mix(in srgb, var(--border-strong) 45%, transparent) 1px,
    transparent 1px
  );
  background-size: 12px 12px;
}
</style>
