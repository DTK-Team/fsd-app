<script setup lang="ts">
import { computed } from "vue";
import type { ShapeKind, ShapeStyle } from "@drawteam/contract";
import { blockSize } from "../../lib/canvas/blocks/build";
import type { BlockPart, BlockPreset } from "../../lib/canvas/blocks/parts";
import { DEFAULT_TEXT, KIND_STYLE } from "../../lib/canvas/defaults";
import { NODE_COLORS } from "../../lib/canvas/tokens";

const props = defineProps<{ block: BlockPreset }>();

// Khung nhỏ nhất: element bé (icon, nhãn) không bị phóng quá to.
const MIN_VIEW_WIDTH = 110;
const MIN_VIEW_HEIGHT = 65;
const VIEW_MARGIN = 2;
const INPUT_PADDING = 12;
const LINE_HEIGHT = 1.1;

/** Hình xem trước theo Dark Mode của app, còn màu khối trên canvas giữ nguyên. */
const THEME_COLORS: Record<string, string> = {
  [NODE_COLORS.background]: "var(--bg-app)",
  [NODE_COLORS.muted]: "var(--bg-canvas)",
  [NODE_COLORS.border]: "var(--border-default)",
  [NODE_COLORS.divider]: "var(--border-strong)",
  [NODE_COLORS.borderStrong]: "var(--text-secondary)",
  [NODE_COLORS.primary]: "var(--primary)",
};
const themed = (color: string | null | undefined) =>
  color ? (THEME_COLORS[color] ?? color) : "none";

// Frame và navbar lớn cỡ trang nên có hình vẽ riêng cho dễ nhìn.
const customKind = computed<ShapeKind | null>(() => {
  const { parts } = props.block;
  const kind = parts[0].kind;
  return parts.length === 1 && (kind === "frame" || kind === "navbar") ? kind : null;
});

const viewBox = computed(() => {
  const size = blockSize(props.block);
  const width = Math.max(size.width + VIEW_MARGIN * 2, MIN_VIEW_WIDTH);
  const height = Math.max(size.height + VIEW_MARGIN * 2, MIN_VIEW_HEIGHT);
  return `${(size.width - width) / 2} ${(size.height - height) / 2} ${width} ${height}`;
});

function textLines(part: BlockPart, style: ShapeStyle) {
  const content = part.text ?? DEFAULT_TEXT[part.kind];
  if (!content) return [];
  const align = style.textAlign ?? (part.kind === "button" ? "center" : "left");
  const vertical = style.verticalAlign ?? (part.kind === "text" ? "top" : "middle");
  const inset = part.kind === "input" ? INPUT_PADDING : 0;
  const lines = content.split("\n");
  const step = style.fontSize * LINE_HEIGHT;
  const free = part.height - lines.length * step;
  const top = vertical === "top" ? 0 : vertical === "middle" ? free / 2 : free;
  const x = align === "center" ? part.width / 2 : align === "right" ? part.width - inset : inset;
  const anchor = align === "center" ? "middle" : align === "right" ? "end" : "start";
  return lines.map((text, i) => ({ text, x, y: top + step * (i + 0.5), anchor }));
}

const shapes = computed(() =>
  props.block.parts.map((part) => {
    const style: ShapeStyle = { ...KIND_STYLE[part.kind], ...part.style };
    return {
      part,
      style,
      fill: themed(style.fill),
      stroke: style.strokeWidth > 0 ? themed(style.stroke) : "none",
      radius: Math.min(style.borderRadius, part.width / 2, part.height / 2),
      transform: `translate(${part.x} ${part.y}) rotate(${part.rotation ?? 0})`,
      lines: textLines(part, style),
    };
  })
);
</script>

<template>
  <svg
    v-if="customKind === 'frame'"
    viewBox="0 0 88 52"
    class="h-[52px] w-[88px]"
    aria-hidden="true"
  >
    <text x="8" y="9" fill="var(--text-secondary)" font-size="8">Frame</text>
    <rect x="8.5" y="12.5" width="71" height="37" fill="none" stroke="var(--text-secondary)" />
    <path d="M8.5 21.5h71" stroke="var(--border-default)" />
  </svg>
  <svg
    v-else-if="customKind === 'navbar'"
    viewBox="0 0 88 52"
    class="h-[52px] w-[88px]"
    aria-hidden="true"
  >
    <path d="M4 36.5h80" stroke="var(--border-strong)" />
    <rect x="5" y="21" width="9" height="9" rx="2" fill="var(--primary)" />
    <text x="18" y="28.5" fill="var(--text-primary)" font-size="8" font-weight="600">Brand</text>
    <rect x="62" y="19" width="21" height="12" rx="3" fill="var(--primary)" />
  </svg>
  <svg v-else :viewBox="viewBox" class="h-[56px] w-[96px]" aria-hidden="true">
    <g
      v-for="(shape, index) in shapes"
      :key="index"
      :transform="shape.transform"
      :opacity="shape.style.opacity"
    >
      <rect
        v-if="shape.part.kind !== 'text'"
        :width="shape.part.width"
        :height="shape.part.height"
        :rx="shape.radius"
        :fill="shape.fill"
        :stroke="shape.stroke"
        vector-effect="non-scaling-stroke"
      />
      <path
        v-if="shape.part.kind === 'image'"
        :d="`M0 0L${shape.part.width} ${shape.part.height}M${shape.part.width} 0L0 ${shape.part.height}`"
        stroke="var(--border-strong)"
        vector-effect="non-scaling-stroke"
      />
      <text
        v-for="(line, i) in shape.lines"
        :key="i"
        :x="line.x"
        :y="line.y"
        :text-anchor="line.anchor"
        :fill="themed(shape.style.color)"
        :font-size="shape.style.fontSize"
        :font-family="shape.style.fontFamily"
        :font-weight="shape.style.fontBold ? 700 : 400"
        :font-style="shape.style.fontItalic ? 'italic' : 'normal'"
        :text-decoration="shape.style.textUnderline ? 'underline' : undefined"
        dominant-baseline="central"
        xml:space="preserve"
      >
        {{ line.text }}
      </text>
    </g>
  </svg>
</template>
