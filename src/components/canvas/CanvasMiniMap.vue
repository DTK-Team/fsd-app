<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from "vue";
import { Map as MapIcon, X } from "lucide-vue-next";
import type { ShapeNode } from "@fsd/contract";
import { useLocale } from "../../composables/useLocale";
import { readConnector, routePath, type ConnectorGeometry } from "../../lib/canvas/connector";
import { nodeBounds, type Bounds } from "../../lib/canvas/frame";
import {
  MINIMAP_HEIGHT,
  MINIMAP_WIDTH,
  clampAnchor,
  fitMap,
  mapToWorld,
  unionOf,
  type Anchor,
  type MapTransform,
} from "../../lib/canvas/minimap";
import type { PeerPointer } from "../../lib/canvas/ruler";

const props = defineProps<{
  /** Đã sắp theo zIndex. */
  nodes: ShapeNode[];
  geometries: ReadonlyMap<string, ConnectorGeometry>;
  selectedIds: string[];
  peers: PeerPointer[];
  /** Khung nhìn của canvas chính. */
  scale: number;
  position: { x: number; y: number };
  viewSize: { width: number; height: number };
  /** Bề dày thước ở mép trên và trái. */
  inset: number;
}>();
const emit = defineEmits<{ (e: "navigate", x: number, y: number): void }>();

const VISIBLE_STORAGE_KEY = "fsd.canvas.minimapVisible";
const { t } = useLocale();

function readVisible() {
  try {
    return localStorage.getItem(VISIBLE_STORAGE_KEY) !== "false";
  } catch {
    return true;
  }
}
const visible = ref(readVisible());
function setVisible(next: boolean) {
  visible.value = next;
  try {
    localStorage.setItem(VISIBLE_STORAGE_KEY, String(next));
  } catch {
    // localStorage bị chặn/đầy: chỉ không nhớ được lựa chọn.
  }
}

const POSITION_STORAGE_KEY = "fsd.canvas.minimapPosition";
const DEFAULT_ANCHOR: Anchor = { right: 20, bottom: 80 };
/** Viền quanh bản đồ để nắm kéo. */
const GRIP = 8;
/** Nhúc nhích dưới mức này (px) vẫn là một cú bấm. */
const DRAG_THRESHOLD = 4;

function readAnchor(): Anchor {
  try {
    const saved = JSON.parse(localStorage.getItem(POSITION_STORAGE_KEY) ?? "null");
    if (Number.isFinite(saved?.right) && Number.isFinite(saved?.bottom)) return saved;
  } catch {
    // dữ liệu hỏng hoặc localStorage bị chặn: dùng chỗ mặc định.
  }
  return DEFAULT_ANCHOR;
}

const anchor = ref(readAnchor());
const elementSize = computed(() =>
  visible.value
    ? { width: MINIMAP_WIDTH + GRIP * 2 + 2, height: MINIMAP_HEIGHT + GRIP * 2 + 2 }
    : { width: 40, height: 40 }
);
/** Kẹp lại mỗi khi canvas đổi cỡ (kéo thanh bên, thu cửa sổ); chỗ đã chọn vẫn được nhớ. */
const placed = computed(() =>
  clampAnchor(anchor.value, elementSize.value, props.viewSize, props.inset)
);

let grab: { x: number; y: number; from: Anchor } | null = null;
let moved = false;

function startMove(e: PointerEvent) {
  if (e.button !== 0) return;
  grab = { x: e.clientX, y: e.clientY, from: placed.value };
  moved = false;
  (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
}
function move(e: PointerEvent) {
  if (!grab) return;
  const dx = e.clientX - grab.x;
  const dy = e.clientY - grab.y;
  if (!moved && Math.hypot(dx, dy) < DRAG_THRESHOLD) return;
  moved = true;
  anchor.value = clampAnchor(
    { right: grab.from.right - dx, bottom: grab.from.bottom - dy },
    elementSize.value,
    props.viewSize,
    props.inset
  );
}
function endMove() {
  if (!grab) return;
  grab = null;
  if (!moved) return;
  try {
    localStorage.setItem(POSITION_STORAGE_KEY, JSON.stringify(anchor.value));
  } catch {
    // chỉ không nhớ được chỗ đặt.
  }
}
/** Thả sau khi kéo nút thì trình duyệt vẫn bắn `click`: đó không phải lệnh mở. */
function openMap() {
  if (!moved) setVisible(true);
  moved = false;
}

const viewBounds = computed<Bounds>(() => ({
  left: -props.position.x / props.scale,
  top: -props.position.y / props.scale,
  right: (props.viewSize.width - props.position.x) / props.scale,
  bottom: (props.viewSize.height - props.position.y) / props.scale,
}));
const contentBounds = computed(() => {
  const boxes = props.nodes
    .filter((node) => node.visible && !props.geometries.has(node.id))
    .map(nodeBounds);
  return boxes.length > 0 ? unionOf(boxes, boxes[0]) : null;
});

/** Trong lúc kéo thì giữ nguyên tỉ lệ, nếu không bản đồ co giãn theo chính tay đang kéo. */
const dragMap = ref<MapTransform | null>(null);
const map = computed(() => {
  if (dragMap.value) return dragMap.value;
  const content = contentBounds.value;
  return fitMap(content ? unionOf([content], viewBounds.value) : viewBounds.value);
});

const canvasRef = ref<HTMLCanvasElement | null>(null);
let frame = 0;

function draw() {
  frame = 0;
  const canvas = canvasRef.value;
  const context = canvas?.getContext("2d");
  if (!canvas || !context) return;
  const ratio = window.devicePixelRatio || 1;
  canvas.width = MINIMAP_WIDTH * ratio;
  canvas.height = MINIMAP_HEIGHT * ratio;

  const css = getComputedStyle(canvas);
  const accent = css.getPropertyValue("--accent-primary").trim();
  const muted = css.getPropertyValue("--text-secondary").trim();
  const paper = css.getPropertyValue("--bg-elevated").trim();
  const { scale, offsetX, offsetY } = map.value;
  context.setTransform(ratio * scale, 0, 0, ratio * scale, ratio * offsetX, ratio * offsetY);
  /** 1px trên bản đồ, tính theo đơn vị bản vẽ. */
  const pixel = 1 / scale;
  const selected = new Set(props.selectedIds);

  for (const node of props.nodes) {
    if (!node.visible) continue;
    const highlight = selected.has(node.id);
    const geometry = props.geometries.get(node.id);
    context.globalAlpha = 1;
    context.lineWidth = pixel;
    if (geometry) {
      context.save();
      context.translate(geometry.x, geometry.y);
      context.rotate((geometry.rotation * Math.PI) / 180);
      context.strokeStyle = highlight ? accent : muted;
      context.beginPath();
      for (const { x, y } of routePath(geometry, readConnector(node).route).points) {
        context.lineTo(x, y);
      }
      context.stroke();
      context.restore();
      continue;
    }
    context.save();
    context.translate(node.x, node.y);
    context.rotate((node.rotation * Math.PI) / 180);
    // Khối quá bé vẫn phải để lại một chấm trên bản đồ.
    const width = Math.max(node.width, pixel);
    const height = Math.max(node.height, pixel);
    if (node.kind === "frame") {
      context.fillStyle = paper;
      context.fillRect(0, 0, width, height);
      context.strokeStyle = highlight ? accent : muted;
      context.strokeRect(0, 0, width, height);
    } else {
      context.globalAlpha = highlight ? 1 : 0.45;
      context.fillStyle = highlight ? accent : muted;
      context.fillRect(0, 0, width, height);
    }
    context.restore();
  }

  context.globalAlpha = 1;
  for (const peer of props.peers) {
    context.fillStyle = peer.color;
    context.beginPath();
    context.arc(peer.x, peer.y, pixel * 3, 0, Math.PI * 2);
    context.fill();
  }

  const view = viewBounds.value;
  context.fillStyle = accent;
  context.globalAlpha = 0.1;
  context.fillRect(view.left, view.top, view.right - view.left, view.bottom - view.top);
  context.globalAlpha = 1;
  context.strokeStyle = accent;
  context.lineWidth = pixel * 1.5;
  context.strokeRect(view.left, view.top, view.right - view.left, view.bottom - view.top);
}

/** Gộp nhiều thay đổi trong một khung hình thành một lần vẽ. */
function schedule() {
  if (!frame) frame = requestAnimationFrame(draw);
}

watch(
  [
    map,
    viewBounds,
    () => props.nodes,
    () => props.geometries,
    () => props.selectedIds,
    () => props.peers,
    canvasRef,
  ],
  schedule
);

// Đổi sáng/tối chỉ đổi class trên <html>, không đổi prop nào.
const themeObserver = new MutationObserver(schedule);
onMounted(() => {
  themeObserver.observe(document.documentElement, {
    attributes: true,
    attributeFilter: ["class"],
  });
  schedule();
});
onBeforeUnmount(() => {
  themeObserver.disconnect();
  cancelAnimationFrame(frame);
});

function navigate(e: PointerEvent) {
  const rect = canvasRef.value?.getBoundingClientRect();
  if (!rect || !dragMap.value) return;
  const world = mapToWorld({ x: e.clientX - rect.left, y: e.clientY - rect.top }, dragMap.value);
  emit("navigate", world.x, world.y);
}
function onPointerDown(e: PointerEvent) {
  if (e.button !== 0) return;
  dragMap.value = map.value;
  canvasRef.value?.setPointerCapture(e.pointerId);
  navigate(e);
}
function endDrag() {
  dragMap.value = null;
}
</script>

<template>
  <!-- mousedown.prevent: giữ focus ở canvas để phím tắt vẫn hoạt động. -->
  <div
    class="absolute z-10"
    :style="{ right: `${placed.right}px`, bottom: `${placed.bottom}px` }"
    @mousedown.prevent
    @wheel.stop.prevent
    @dragover.stop
    @drop.stop
  >
    <div
      v-if="visible"
      class="relative cursor-grab touch-none rounded-xl border border-[var(--border-default)] bg-[var(--bg-elevated)] shadow-lg active:cursor-grabbing"
      :style="{ padding: `${GRIP}px` }"
      :title="t('minimap.move')"
      @pointerdown.self="startMove"
      @pointermove.self="move"
      @pointerup.self="endMove"
      @lostpointercapture.self="endMove"
    >
      <canvas
        ref="canvasRef"
        class="block cursor-pointer touch-none rounded-md bg-[var(--bg-canvas)]"
        title=""
        :style="{ width: `${MINIMAP_WIDTH}px`, height: `${MINIMAP_HEIGHT}px` }"
        role="img"
        :aria-label="t('minimap.title')"
        @pointerdown="onPointerDown"
        @pointermove="navigate"
        @pointerup="endDrag"
        @lostpointercapture="endDrag"
      />
      <button
        type="button"
        class="absolute top-2.5 right-2.5 inline-flex h-5 w-5 cursor-pointer items-center justify-center rounded-md bg-[var(--bg-elevated)] text-[var(--text-secondary)] shadow-sm hover:text-[var(--text-primary)]"
        :title="t('minimap.hide')"
        :aria-label="t('minimap.hide')"
        @click="setVisible(false)"
      >
        <X class="h-3 w-3" />
      </button>
    </div>
    <button
      v-else
      type="button"
      class="inline-flex h-10 w-10 cursor-pointer touch-none items-center justify-center rounded-xl border border-[var(--border-default)] bg-[var(--bg-elevated)] text-[var(--text-secondary)] shadow-lg hover:text-[var(--text-primary)]"
      :title="t('minimap.show')"
      :aria-label="t('minimap.show')"
      @pointerdown="startMove"
      @pointermove="move"
      @pointerup="endMove"
      @lostpointercapture="endMove"
      @click="openMap"
    >
      <MapIcon class="h-4 w-4" />
    </button>
  </div>
</template>
