<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch, type ShallowRef } from "vue";
import { useTheme } from "../../composables/useTheme";
import type { Bounds } from "../../lib/canvas/frame";
import { formatRulerLabel, RULER_SIZE, rulerStep, type PeerPointer } from "../../lib/canvas/ruler";

const props = defineProps<{
  width: number;
  height: number;
  scale: number;
  offsetX: number;
  offsetY: number;
  pointerX: number | null;
  pointerY: number | null;
  selectionBounds: Bounds | null;
  /** Nhận cả ref: chuột người khác di chuyển liên tục, chỉ thước vẽ lại. */
  peers: Readonly<ShallowRef<PeerPointer[]>>;
}>();

const emit = defineEmits<{
  (e: "reset-view"): void;
  (e: "jump-to-peer", peerId: string): void;
}>();

const { isDark } = useTheme();
const hCanvasRef = ref<HTMLCanvasElement | null>(null);
const vCanvasRef = ref<HTMLCanvasElement | null>(null);

interface RulerPalette {
  bg: string;
  border: string;
  tick: string;
  label: string;
  accent: string;
  selectionBand: string;
}

function getPalette(dark: boolean): RulerPalette {
  return dark
    ? {
        bg: "#141416",
        border: "#2e2e34",
        tick: "#8b8b95",
        label: "#b4b4bd",
        accent: "#3b82f6",
        selectionBand: "rgba(59, 130, 246, 0.22)",
      }
    : {
        bg: "#ffffff",
        border: "#e4e4e7",
        tick: "#6b6b70",
        label: "#3f3f46",
        accent: "#2563eb",
        selectionBand: "rgba(37, 99, 235, 0.14)",
      };
}

const FONT = '11px "Segoe UI", system-ui, -apple-system, sans-serif';
/** Kiểu Word: giữa hai số là chấm, vạch ngắn, chấm (theo phần tư của một khoảng). */
const TICK_HEIGHT = 6;
const DOT_SIZE = 1.5;
/** Mốc con trỏ: ngũ giác nhọn đầu, hai góc đáy bo tròn. */
const MARKER = { halfWidth: 5.5, height: 13, tip: 5.5, radius: 2.5 } as const;
const MARKER_BORDER = 1;
/** Phần mốc lồi ra khỏi mép thước, đè lên canvas. */
const MARKER_OVERHANG = 4;
/** Dải vẽ rộng hơn thước đủ cho phần lồi và bóng đổ của mốc. */
const TRACK_SIZE = RULER_SIZE + MARKER_OVERHANG + 3;
/** Số, vạch và chấm cùng nằm giữa chiều cao thước. */
const MIDDLE = RULER_SIZE / 2;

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

function drawMarker(ctx: CanvasRenderingContext2D, x: number, color: string) {
  const { halfWidth, height, tip, radius } = MARKER;
  const bottom = RULER_SIZE + MARKER_OVERHANG;
  const top = bottom - height;
  const left = x - halfWidth;
  const right = x + halfWidth;
  const outline = new Path2D();
  outline.moveTo(x, top);
  outline.lineTo(right, top + tip);
  outline.arcTo(right, bottom, left, bottom, radius);
  outline.arcTo(left, bottom, left, top + tip, radius);
  outline.lineTo(left, top + tip);
  outline.closePath();

  ctx.save();
  ctx.shadowColor = "rgba(0, 0, 0, 0.2)";
  ctx.shadowBlur = 2;
  // Viền đen chỉ nằm ngoài: nét gấp đôi rồi để phần tô đè lên nửa trong.
  ctx.lineWidth = MARKER_BORDER * 2;
  ctx.lineJoin = "round";
  ctx.strokeStyle = "#000000";
  ctx.stroke(outline);
  ctx.shadowColor = "transparent";
  ctx.fillStyle = color;
  ctx.fill(outline);
  ctx.restore();
}

/** Người ở ngoài khung nhìn: mốc dừng ở mép thước để vẫn bấm tới được. */
function clampMark(at: number, end: number): number {
  return Math.min(end - MARKER.halfWidth, Math.max(RULER_SIZE + MARKER.halfWidth, at));
}

/** Tên canh giữa mốc, trừ khi mốc sát hai đầu thước thì canh theo mép để không bị cắt. */
const NAME_EDGE = 90;

/** Vùng rê chuột và bấm đè lên từng mốc của người khác (mốc được vẽ trên canvas). */
const peerTargets = computed(() => {
  const top = `${RULER_SIZE + MARKER_OVERHANG - MARKER.height}px`;
  const width = `${MARKER.halfWidth * 2}px`;
  const height = `${MARKER.height}px`;
  return props.peers.value.flatMap(({ id, name, x, y }) => {
    const left = clampMark(x, props.width);
    const align = left < NAME_EDGE ? "start" : left > props.width - NAME_EDGE ? "end" : "middle";
    return [
      {
        key: `${id}-x`,
        id,
        name,
        side: `is-top align-${align}`,
        style: { left: `${left - MARKER.halfWidth}px`, top, width, height },
      },
      {
        key: `${id}-y`,
        id,
        name,
        side: "is-left",
        style: {
          top: `${clampMark(y, props.height) - MARKER.halfWidth}px`,
          left: top,
          width: height,
          height: width,
        },
      },
    ];
  });
});

interface Axis {
  length: number;
  offset: number;
  pointer: number | null;
  peers: { at: number; color: string }[];
  /** Đoạn mà các khối đang chọn chiếm trên trục, theo toạ độ canvas. */
  selection: [number, number] | null;
  /** Vị trí theo màn hình → vị trí trên dải đang vẽ (thước dọc được vẽ xoay). */
  place: (screen: number) => number;
}

/** Vẽ một thước nằm ngang cao RULER_SIZE; mép dưới của dải là mép giáp canvas. */
function drawAxis(ctx: CanvasRenderingContext2D, dpr: number, palette: RulerPalette, axis: Axis) {
  const { length, offset, pointer, peers, selection, place } = axis;
  /** Đường đánh dấu hết chiều cao thước (mép vùng đang chọn). */
  const edgeLine = (at: number) => {
    const x = snap(at, dpr);
    ctx.strokeStyle = palette.accent;
    ctx.beginPath();
    ctx.moveTo(x, 0);
    ctx.lineTo(x, RULER_SIZE);
    ctx.stroke();
  };

  ctx.clearRect(0, 0, length, TRACK_SIZE);
  ctx.fillStyle = palette.bg;
  ctx.fillRect(0, 0, length, RULER_SIZE);
  ctx.lineWidth = 1;

  if (selection) {
    const [start, end] = selection.map((value) => place(value * props.scale + offset - RULER_SIZE));
    ctx.fillStyle = palette.selectionBand;
    ctx.fillRect(Math.min(start, end), 0, Math.abs(end - start), RULER_SIZE);
    edgeLine(start);
    edgeLine(end);
  }

  ctx.font = FONT;
  ctx.textBaseline = "middle";
  ctx.textAlign = "center";
  const spacing = rulerStep(props.scale).major * props.scale;
  const origin = offset - RULER_SIZE;
  const first = Math.floor(-origin / spacing);
  const last = Math.ceil((length - origin) / spacing);
  for (let index = first; index <= last; index++) {
    const start = origin + index * spacing;
    ctx.fillStyle = palette.label;
    ctx.fillText(formatRulerLabel((index * spacing) / props.scale), place(start), MIDDLE + 0.5);
    ctx.fillStyle = palette.tick;
    for (const quarter of [1, 3]) {
      const x = place(start + (spacing * quarter) / 4);
      ctx.fillRect(x - DOT_SIZE / 2, MIDDLE - DOT_SIZE / 2, DOT_SIZE, DOT_SIZE);
    }
    ctx.fillRect(
      snap(place(start + spacing / 2), dpr) - 0.5,
      MIDDLE - TICK_HEIGHT / 2,
      1,
      TICK_HEIGHT
    );
  }

  // Viền giáp canvas.
  ctx.strokeStyle = palette.border;
  ctx.beginPath();
  const edge = snap(RULER_SIZE - 1, dpr);
  ctx.moveTo(0, edge);
  ctx.lineTo(length, edge);
  ctx.stroke();

  // Con trỏ chuột: của mình vẽ trước, của người khác nằm trên vì bấm tới được.
  const marks = pointer === null ? [] : [{ at: pointer, color: palette.accent }];
  for (const { at, color } of peers) marks.push({ at: clampMark(at, length + RULER_SIZE), color });
  for (const mark of marks) {
    const at = mark.at - RULER_SIZE;
    if (at >= 0 && at <= length) drawMarker(ctx, place(at), mark.color);
  }
}

function drawHorizontal(dpr: number, palette: RulerPalette) {
  const canvas = hCanvasRef.value;
  const length = Math.max(0, props.width - RULER_SIZE);
  if (!canvas || length <= 0) return;
  const ctx = prepareCanvas(canvas, length, TRACK_SIZE, dpr);
  if (!ctx) return;
  const box = props.selectionBounds;
  drawAxis(ctx, dpr, palette, {
    length,
    offset: props.offsetX,
    pointer: props.pointerX,
    peers: props.peers.value.map(({ x, color }) => ({ at: x, color })),
    selection: box ? [box.left, box.right] : null,
    place: (screen) => screen,
  });
}

function drawVertical(dpr: number, palette: RulerPalette) {
  const canvas = vCanvasRef.value;
  const length = Math.max(0, props.height - RULER_SIZE);
  if (!canvas || length <= 0) return;
  const ctx = prepareCanvas(canvas, TRACK_SIZE, length, dpr);
  if (!ctx) return;
  // Xoay 90° ngược chiều kim đồng hồ: số đọc từ dưới lên, mép dưới của dải thành mép phải.
  ctx.translate(0, length);
  ctx.rotate(-Math.PI / 2);
  const box = props.selectionBounds;
  drawAxis(ctx, dpr, palette, {
    length,
    offset: props.offsetY,
    pointer: props.pointerY,
    peers: props.peers.value.map(({ y, color }) => ({ at: y, color })),
    selection: box ? [box.top, box.bottom] : null,
    place: (screen) => length - screen,
  });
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
    props.peers.value,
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
  <div class="canvas-rulers">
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
      aria-hidden="true"
      class="ruler-track ruler-horizontal"
      :style="{ left: `${RULER_SIZE}px`, width: `${Math.max(0, width - RULER_SIZE)}px` }"
    />
    <canvas
      ref="vCanvasRef"
      aria-hidden="true"
      class="ruler-track ruler-vertical"
      :style="{ top: `${RULER_SIZE}px`, height: `${Math.max(0, height - RULER_SIZE)}px` }"
    />
    <button
      v-for="target in peerTargets"
      :key="target.key"
      type="button"
      class="peer-target"
      :class="target.side"
      :style="target.style"
      :aria-label="`Đi tới vị trí của ${target.name}`"
      @click="emit('jump-to-peer', target.id)"
    >
      <span class="peer-name">{{ target.name }}</span>
    </button>
  </div>
</template>

<style scoped>
.canvas-rulers {
  --ruler-size: v-bind("`${RULER_SIZE}px`");
  --ruler-track-size: v-bind("`${TRACK_SIZE}px`");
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
  background: var(--bg-app);
  padding: 0;
  font-size: 10px;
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

.peer-target {
  pointer-events: auto;
  position: absolute;
  z-index: 13;
  cursor: pointer;
  border: 0;
  background: transparent;
  padding: 0;
}

.peer-name {
  pointer-events: none;
  position: absolute;
  display: none;
  border: 1px solid var(--border-default);
  border-radius: 6px;
  background: var(--bg-app);
  box-shadow: 0 2px 8px rgba(0, 0, 0, 0.12);
  padding: 2px 8px;
  font-size: 11px;
  font-weight: 500;
  color: var(--text-primary);
  white-space: nowrap;
}

.peer-target:hover .peer-name,
.peer-target:focus-visible .peer-name {
  display: block;
}

.is-top .peer-name {
  top: calc(100% + 4px);
}

.align-middle .peer-name {
  left: 50%;
  transform: translateX(-50%);
}

.align-start .peer-name {
  left: 0;
}

.align-end .peer-name {
  right: 0;
}

.is-left .peer-name {
  top: 50%;
  left: calc(100% + 4px);
  transform: translateY(-50%);
}

.ruler-track {
  position: absolute;
  display: block;
}

.ruler-horizontal {
  top: 0;
  height: var(--ruler-track-size);
}

.ruler-vertical {
  left: 0;
  width: var(--ruler-track-size);
}
</style>
