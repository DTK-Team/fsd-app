<script setup lang="ts">
import { columnKeys, entityMetrics, isEntity, readEntity } from "../../lib/canvas/entity";
import { computed } from "vue";
import type { ShapeKind, ShapeStyle } from "@fsd/contract";
import { blockSize, buildBlockNodes } from "../../lib/canvas/blocks/build";
import type { BlockPart, BlockPreset } from "../../lib/canvas/blocks/parts";
import {
  isConnector,
  placedCaps,
  readConnector,
  resolveGeometry,
  routePath,
} from "../../lib/canvas/connector";
import { DEFAULT_TEXT, KIND_STYLE } from "../../lib/canvas/defaults";
import { isEllipseShape, isPolygonKind, outlinePoints } from "../../lib/canvas/shapes";
import { MAX_LINE_THICKNESS, NODE_COLORS } from "../../lib/canvas/tokens";

const props = defineProps<{
  block: BlockPreset;
  /** Ô nhỏ trên thanh khối nhanh. */ compact?: boolean;
  /** Vẽ đúng khối thật, không thay bằng hình minh họa của frame/navbar. */ exact?: boolean;
}>();

// Khung nhỏ nhất: element bé (icon, nhãn) không bị phóng quá to.
const MIN_VIEW = { width: 110, height: 65 };
const MIN_VIEW_COMPACT = { width: 48, height: 36 };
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
  if (props.exact) return null;
  const { parts } = props.block;
  const kind = parts[0].kind;
  return parts.length === 1 && (kind === "frame" || kind === "navbar") ? kind : null;
});

const viewBox = computed(() => {
  // Đường cong, vòng, gấp có thể vượt ra ngoài đoạn nối hai đầu.
  const reach = connectors.value.flatMap((item) => item.reach);
  const box = blockSize(props.block);
  const left = Math.min(0, ...reach.map((point) => point.x));
  const top = Math.min(0, ...reach.map((point) => point.y));
  const size = {
    width: Math.max(box.width, ...reach.map((point) => point.x)) - left,
    height: Math.max(box.height, ...reach.map((point) => point.y)) - top,
  };
  const min = props.compact ? MIN_VIEW_COMPACT : MIN_VIEW;
  const width = Math.max(size.width + VIEW_MARGIN * 2, min.width);
  const height = Math.max(size.height + VIEW_MARGIN * 2, min.height);
  return `${left + (size.width - width) / 2} ${top + (size.height - height) / 2} ${width} ${height}`;
});

/** Thực thể: tên ở trên, dưới là từng dòng "khóa tên: kiểu". */
function entityLines(part: BlockPart, style: ShapeStyle) {
  const { name, columns } = readEntity(part.text);
  const { header, row, padding } = entityMetrics(style.fontSize);
  const title = { text: name, x: part.width / 2, y: header / 2, anchor: "middle" };
  const rows = columns.map((column, i) => ({
    text: [columnKeys(column), column.name, column.type].filter(Boolean).join("  "),
    x: padding,
    y: header + padding / 2 + row * (i + 0.5),
    anchor: "start",
  }));
  return [title, ...rows];
}

function textLines(part: BlockPart, style: ShapeStyle) {
  if (isEntity({ kind: part.kind, text: part.text ?? null })) return entityLines(part, style);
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

function cornerRadius(part: BlockPart, style: ShapeStyle) {
  const rx = part.width / 2;
  const ry = part.height / 2;
  if (isEllipseShape({ kind: part.kind, style })) return { rx, ry };
  const radius = Math.min(style.borderRadius, rx, ry);
  return { rx: radius, ry: radius };
}

const CONNECTOR_LABEL_SIZE = 12;

/** Dây nối: dựng thử element để lấy đúng vị trí hai đầu. */
const connectors = computed(() => {
  if (!props.block.parts.some((part) => part.connector)) return [];
  return buildBlockNodes(props.block, { x: 0, y: 0 }, [])
    .filter(isConnector)
    .map((node) => {
      const connector = readConnector(node);
      const angle = (node.rotation * Math.PI) / 180;
      const geometry = resolveGeometry(node, new Map());
      const path = routePath(geometry, connector.route);
      return {
        transform: `translate(${node.x} ${node.y}) rotate(${node.rotation})`,
        data: path.data,
        reach: path.points.map(({ x, y }) => ({
          x: node.x + x * Math.cos(angle) - y * Math.sin(angle),
          y: node.y + x * Math.sin(angle) + y * Math.cos(angle),
        })),
        dash: node.style.strokeStyle === "dashed" ? "4 2" : undefined,
        caps: placedCaps(connector, path),
        label: connector.label,
        labelX: node.x + (Math.cos(angle) * node.width) / 2,
        labelY: node.y + (Math.sin(angle) * node.width) / 2 - CONNECTOR_LABEL_SIZE,
      };
    });
});

const shapes = computed(() =>
  props.block.parts
    .filter((part) => !part.connector)
    .map((part) => {
      const style: ShapeStyle = { ...KIND_STYLE[part.kind], ...part.style };
      return {
        part,
        style,
        fill: themed(style.fill),
        stroke: style.strokeWidth > 0 ? themed(style.stroke) : "none",
        radius: cornerRadius(part, style),
        polygon: isPolygonKind(part.kind)
          ? outlinePoints(part.kind, part.width, part.height).join(" ")
          : null,
        dash: style.strokeStyle === "dashed" ? "4 2" : undefined,
        // Đường nét đứt: chỉ vẽ một cạnh, hai cạnh chồng nhau sẽ thành nét liền.
        isDashedLine: style.strokeStyle === "dashed" && part.height <= MAX_LINE_THICKNESS,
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
    :class="compact ? 'h-6 w-8' : 'h-[52px] w-[88px]'"
    aria-hidden="true"
  >
    <text x="8" y="9" fill="var(--text-secondary)" font-size="8">Frame</text>
    <rect x="8.5" y="12.5" width="71" height="37" fill="none" stroke="var(--text-secondary)" />
    <path d="M8.5 21.5h71" stroke="var(--border-default)" />
  </svg>
  <svg
    v-else-if="customKind === 'navbar'"
    viewBox="0 0 88 52"
    :class="compact ? 'h-6 w-8' : 'h-[52px] w-[88px]'"
    aria-hidden="true"
  >
    <path d="M4 36.5h80" stroke="var(--border-strong)" />
    <rect x="5" y="21" width="9" height="9" rx="2" fill="var(--primary)" />
    <text x="18" y="28.5" fill="var(--text-primary)" font-size="8" font-weight="600">Brand</text>
    <rect x="62" y="19" width="21" height="12" rx="3" fill="var(--primary)" />
  </svg>
  <svg
    v-else
    :viewBox="viewBox"
    :class="compact ? 'h-6 w-8' : 'h-[56px] w-[96px]'"
    aria-hidden="true"
  >
    <g v-for="(item, index) in connectors" :key="`link-${index}`" stroke="var(--primary)">
      <g :transform="item.transform">
        <path
          :d="item.data"
          fill="none"
          :stroke-dasharray="item.dash"
          vector-effect="non-scaling-stroke"
        />
        <g
          v-for="(cap, side) in item.caps"
          :key="side"
          :transform="`translate(${cap.x} ${cap.y}) rotate(${cap.angle})`"
        >
          <path :d="cap.closed" fill="var(--bg-app)" vector-effect="non-scaling-stroke" />
          <path :d="cap.open" fill="none" vector-effect="non-scaling-stroke" />
          <path :d="cap.solid" fill="var(--primary)" vector-effect="non-scaling-stroke" />
        </g>
      </g>
      <text
        :x="item.labelX"
        :y="item.labelY"
        text-anchor="middle"
        stroke="none"
        fill="var(--text-primary)"
        :font-size="CONNECTOR_LABEL_SIZE"
      >
        {{ item.label }}
      </text>
    </g>
    <g
      v-for="(shape, index) in shapes"
      :key="index"
      :transform="shape.transform"
      :opacity="shape.style.opacity"
    >
      <path
        v-if="shape.isDashedLine"
        :d="`M0 0H${shape.part.width}`"
        :stroke="shape.stroke"
        :stroke-dasharray="shape.dash"
        vector-effect="non-scaling-stroke"
      />
      <rect
        v-else-if="shape.part.kind !== 'text'"
        :width="shape.part.width"
        :height="shape.part.height"
        :rx="shape.radius.rx"
        :ry="shape.radius.ry"
        :fill="shape.fill"
        :stroke="shape.stroke"
        :stroke-dasharray="shape.dash"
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
