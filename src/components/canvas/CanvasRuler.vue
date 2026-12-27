<script setup lang="ts">
import { onBeforeUnmount, onMounted, ref, watch } from "vue";
import { useTheme } from "../../composables/useTheme";
import type { Bounds } from "../../lib/canvas/frame";
import { buildRulerTicks, RULER_SIZE } from "../../lib/canvas/ruler";

const props = defineProps<{
  width: number;
  height: number;
  scale: number;
  offsetX: number;
  offsetY: number;
  pointerX: number | null;
  pointerY: number | null;
  selectionBounds: Bounds | null;
}>();

const emit = defineEmits<{
  (e: "reset-view"): void;
}>();

const { isDark } = useTheme();
const hCanvasRef = ref<HTMLCanvasElement | null>(null);
const vCanvasRef = ref<HTMLCanvasElement | null>(null);

interface RulerPalette {
  bg: string;
  border: string;
  majorTick: string;
  minorTick: string;
  label: string;
  originLabel: string;
  accent: string;
  selectionBand: string;
}

function getPalette(dark: boolean): RulerPalette {
  return dark
    ? {
        bg: "#18181b",
        border: "#2e2e34",
        majorTick: "#71717a",
        minorTick: "#3f3f46",
        label: "#9ca3af",
        originLabel: "#f3f4f6",
        accent: "#3b82f6",
        selectionBand: "rgba(59, 130, 246, 0.16)",
      }
    : {
        bg: "#f8f9fa",
        border: "#e4e4e7",
        majorTick: "#a1a1aa",
        minorTick: "#d4d4d8",
        label: "#52525b",
        originLabel: "#09090b",
        accent: "#2563eb",
        selectionBand: "rgba(37, 99, 235, 0.12)",
      };
}

const FONT = '500 9.5px "Inter", system-ui, -apple-system, sans-serif';

function snap(value: number, dpr: number): number {
  return (Math.floor(value * dpr) + 0.5) / dpr;
}

function prepareCanvas(canvas: HTMLCanvasElement, w: number, h: number, dpr: number) {
  const pw = Math.max(1, Math.round(w * dpr));
  const ph = Math.max(1, Math.round(h * dpr));
  if (canvas.width !== pw) canvas.width = pw;
  if (canvas.height !== ph) canvas.height = ph;
  const ctx = canvas.getContext("2d");
  if (!ctx) return null;
  ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
  return ctx;
}

function drawHorizontal(dpr: number, palette: RulerPalette) {
  const canvas = hCanvasRef.value;
  const length = Math.max(0, props.width - RULER_SIZE);
  if (!canvas || length <= 0) return;
  const ctx = prepareCanvas(canvas, length, RULER_SIZE, dpr);
  if (!ctx) return;

  ctx.fillStyle = palette.bg;
  ctx.fillRect(0, 0, length, RULER_SIZE);

  // Vùng chiếu của đối tượng đang chọn (nếu có)
  if (props.selectionBounds) {
    const start = props.selectionBounds.left * props.scale + props.offsetX - RULER_SIZE;
    const end = props.selectionBounds.right * props.scale + props.offsetX - RULER_SIZE;
    const clampedStart = Math.max(0, start);
    const clampedEnd = Math.min(length, end);
    if (clampedEnd > clampedStart) {
      ctx.fillStyle = palette.selectionBand;
      ctx.fillRect(clampedStart, 0, clampedEnd - clampedStart, RULER_SIZE);
      ctx.strokeStyle = palette.accent;
      ctx.lineWidth = 1;
      if (start >= 0 && start <= length) {
        const sx = snap(start, dpr);
        ctx.beginPath();
        ctx.moveTo(sx, 0);
        ctx.lineTo(sx, RULER_SIZE);
        ctx.stroke();
      }
      if (end >= 0 && end <= length) {
        const ex = snap(end, dpr);
        ctx.beginPath();
        ctx.moveTo(ex, 0);
        ctx.lineTo(ex, RULER_SIZE);
        ctx.stroke();
      }
    }
  }

  const ticks = buildRulerTicks(RULER_SIZE, props.offsetX, props.scale, length);
  ctx.font = FONT;
  ctx.textBaseline = "top";
  ctx.textAlign = "left";
  ctx.lineWidth = 1;

  for (const tick of ticks) {
    const x = snap(tick.screen, dpr);
    const isMajor = tick.kind === "major";
    const tickHeight = isMajor ? RULER_SIZE : tick.kind === "medium" ? 9 : 5;
    ctx.strokeStyle = isMajor ? palette.majorTick : palette.minorTick;
    ctx.beginPath();
    ctx.moveTo(x, RULER_SIZE - tickHeight);
    ctx.lineTo(x, RULER_SIZE);
    ctx.stroke();

    if (isMajor && tick.label !== undefined) {
      ctx.fillStyle = tick.label === "0" ? palette.originLabel : palette.label;
      ctx.fillText(tick.label, tick.screen + 3, 2);
    }
  }

  // Vạch theo dõi vị trí con trỏ chuột trên canvas
  if (props.pointerX !== null) {
    const px = props.pointerX - RULER_SIZE;
    if (px >= 0 && px <= length) {
      const x = snap(px, dpr);
      ctx.strokeStyle = palette.accent;
      ctx.lineWidth = 1.5;
      ctx.beginPath();
      ctx.moveTo(x, 0);
      ctx.lineTo(x, RULER_SIZE);
      ctx.stroke();
    }
  }

  // Viền dưới
  ctx.strokeStyle = palette.border;
  ctx.lineWidth = 1;
  const by = snap(RULER_SIZE - 1, dpr);
  ctx.beginPath();
  ctx.moveTo(0, by);
  ctx.lineTo(length, by);
  ctx.stroke();
}

function drawVertical(dpr: number, palette: RulerPalette) {
  const canvas = vCanvasRef.value;
  const length = Math.max(0, props.height - RULER_SIZE);
  if (!canvas || length <= 0) return;
  const ctx = prepareCanvas(canvas, RULER_SIZE, length, dpr);
  if (!ctx) return;

  ctx.fillStyle = palette.bg;
  ctx.fillRect(0, 0, RULER_SIZE, length);

  // Vùng chiếu của đối tượng đang chọn (nếu có)
  if (props.selectionBounds) {
    const start = props.selectionBounds.top * props.scale + props.offsetY - RULER_SIZE;
    const end = props.selectionBounds.bottom * props.scale + props.offsetY - RULER_SIZE;
    const clampedStart = Math.max(0, start);
    const clampedEnd = Math.min(length, end);
    if (clampedEnd > clampedStart) {
      ctx.fillStyle = palette.selectionBand;
      ctx.fillRect(0, clampedStart, RULER_SIZE, clampedEnd - clampedStart);
      ctx.strokeStyle = palette.accent;
      ctx.lineWidth = 1;
      if (start >= 0 && start <= length) {
        const sy = snap(start, dpr);
        ctx.beginPath();
        ctx.moveTo(0, sy);
        ctx.lineTo(RULER_SIZE, sy);
        ctx.stroke();
      }
      if (end >= 0 && end <= length) {
        const ey = snap(end, dpr);
        ctx.beginPath();
        ctx.moveTo(0, ey);
        ctx.lineTo(RULER_SIZE, ey);
        ctx.stroke();
      }
    }
  }

  const ticks = buildRulerTicks(RULER_SIZE, props.offsetY, props.scale, length);
  ctx.font = FONT;
  ctx.textBaseline = "top";
  ctx.textAlign = "right";
  ctx.lineWidth = 1;

  for (const tick of ticks) {
    const y = snap(tick.screen, dpr);
    const isMajor = tick.kind === "major";
    const tickWidth = isMajor ? RULER_SIZE : tick.kind === "medium" ? 9 : 5;
    ctx.strokeStyle = isMajor ? palette.majorTick : palette.minorTick;
    ctx.beginPath();
    ctx.moveTo(RULER_SIZE - tickWidth, y);
    ctx.lineTo(RULER_SIZE, y);
    ctx.stroke();

    if (isMajor && tick.label !== undefined) {
      ctx.save();
      ctx.translate(2, tick.screen + 3);
      ctx.rotate(-Math.PI / 2);
      ctx.fillStyle = tick.label === "0" ? palette.originLabel : palette.label;
      ctx.fillText(tick.label, 0, 0);
      ctx.restore();
    }
  }

  // Vạch theo dõi vị trí con trỏ chuột trên canvas
  if (props.pointerY !== null) {
    const py = props.pointerY - RULER_SIZE;
    if (py >= 0 && py <= length) {
      const y = snap(py, dpr);
      ctx.strokeStyle = palette.accent;
      ctx.lineWidth = 1.5;
      ctx.beginPath();
      ctx.moveTo(0, y);
      ctx.lineTo(RULER_SIZE, y);
      ctx.stroke();
    }
  }

  // Viền phải
  ctx.strokeStyle = palette.border;
  ctx.lineWidth = 1;
  const rx = snap(RULER_SIZE - 1, dpr);
  ctx.beginPath();
  ctx.moveTo(rx, 0);
  ctx.lineTo(rx, length);
  ctx.stroke();
}

let rafId = 0;
function scheduleDraw() {
  if (rafId) return;
  rafId = requestAnimationFrame(() => {
    rafId = 0;
    const dpr = window.devicePixelRatio || 1;
    const palette = getPalette(isDark.value);
    drawHorizontal(dpr, palette);
    drawVertical(dpr, palette);
  });
}

watch(
  () => [
    props.width,
    props.height,
    props.scale,
    props.offsetX,
    props.offsetY,
    props.pointerX,
    props.pointerY,
    props.selectionBounds?.left,
    props.selectionBounds?.top,
    props.selectionBounds?.right,
    props.selectionBounds?.bottom,
    isDark.value,
  ],
  scheduleDraw
);

onMounted(scheduleDraw);
onBeforeUnmount(() => {
  if (rafId) cancelAnimationFrame(rafId);
});
</script>

<template>
  <div class="canvas-rulers" aria-hidden="true">
    <button
      type="button"
      class="ruler-corner"
      title="Đơn vị: px (nhấn để đặt lại góc nhìn 100%)"
      tabindex="-1"
      @click="emit('reset-view')"
    >
      px
    </button>
    <canvas
      ref="hCanvasRef"
      class="ruler-track ruler-horizontal"
      :style="{ left: `${RULER_SIZE}px`, width: `${Math.max(0, width - RULER_SIZE)}px` }"
    />
    <canvas
      ref="vCanvasRef"
      class="ruler-track ruler-vertical"
      :style="{ top: `${RULER_SIZE}px`, height: `${Math.max(0, height - RULER_SIZE)}px` }"
    />
  </div>
</template>

<style scoped>
.canvas-rulers {
  --ruler-size: v-bind("`${RULER_SIZE}px`");
  pointer-events: none;
  position: absolute;
  inset: 0;
  z-index: 11;
}

.ruler-corner {
  pointer-events: auto;
  position: absolute;
  top: 0;
  left: 0;
  z-index: 12;
  display: flex;
  width: var(--ruler-size);
  height: var(--ruler-size);
  cursor: pointer;
  align-items: center;
  justify-content: center;
  border: 0;
  border-right: 1px solid var(--border-default);
  border-bottom: 1px solid var(--border-default);
  background: var(--bg-surface);
  padding: 0;
  font-size: 9px;
  font-weight: 600;
  line-height: 1;
  color: var(--text-secondary);
  user-select: none;
  transition:
    color 120ms ease,
    background-color 120ms ease;
}

.ruler-corner:hover {
  background: var(--bg-canvas);
  color: var(--text-primary);
}

.ruler-track {
  position: absolute;
  display: block;
}

.ruler-horizontal {
  top: 0;
  height: var(--ruler-size);
}

.ruler-vertical {
  left: 0;
  width: var(--ruler-size);
}
</style>
