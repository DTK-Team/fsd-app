<script setup lang="ts">
import { computed, ref } from "vue";
import {
  clampView,
  scrollRange,
  thumbOf,
  viewAtThumb,
  type ScrollAxis,
  type ScrollRange,
} from "../../lib/canvas/scroll";

const props = withDefaults(
  defineProps<{ orientation: "horizontal" | "vertical"; axis: ScrollAxis; offset?: number }>(),
  { offset: 0 }
);
const emit = defineEmits<{ (e: "scroll", view: number): void }>();

const THICKNESS = 12;
const PAGE_RATIO = 0.9;

const horizontal = computed(() => props.orientation === "horizontal");
const track = computed(() => Math.max(1, props.axis.viewSize - THICKNESS - props.offset)); // chừa góc giao hai thanh & thước
// Giữ nguyên vùng cuộn trong lúc kéo, nếu không con trượt sẽ chạy khỏi con trỏ.
const drag = ref<{ pointer: number; offset: number; range: ScrollRange } | null>(null);
const range = computed(() => drag.value?.range ?? scrollRange(props.axis));
const thumb = computed(() =>
  thumbOf(props.axis.view, props.axis.viewSize, range.value, track.value)
);
const valueNow = computed(() => {
  const room = track.value - thumb.value.size;
  return room > 0 ? Math.round((thumb.value.offset / room) * 100) : 0;
});
const thumbStyle = computed(() => {
  const { offset, size } = thumb.value;
  return horizontal.value
    ? { left: `${offset}px`, width: `${size}px` }
    : { top: `${offset}px`, height: `${size}px` };
});

const pointerOf = (e: PointerEvent) => (horizontal.value ? e.clientX : e.clientY);

function startDrag(e: PointerEvent) {
  if (e.button !== 0) return;
  (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
  drag.value = { pointer: pointerOf(e), offset: thumb.value.offset, range: range.value };
}

function moveDrag(e: PointerEvent) {
  if (!drag.value) return;
  const offset = drag.value.offset + pointerOf(e) - drag.value.pointer;
  emit(
    "scroll",
    viewAtThumb(offset, thumb.value.size, props.axis.viewSize, drag.value.range, track.value)
  );
}

/** Bấm vào rãnh: cuộn một trang về phía con trỏ. */
function pageToward(e: PointerEvent) {
  if (e.button !== 0) return;
  const at = horizontal.value ? e.offsetX : e.offsetY;
  const step = props.axis.viewSize * PAGE_RATIO * (at < thumb.value.offset ? -1 : 1);
  emit("scroll", clampView(props.axis.view + step, props.axis.viewSize, range.value));
}
</script>

<template>
  <div
    class="canvas-scrollbar"
    :class="[orientation, { 'is-dragging': drag }]"
    role="scrollbar"
    :aria-label="horizontal ? 'Cuộn ngang' : 'Cuộn dọc'"
    :aria-orientation="orientation"
    aria-valuemin="0"
    aria-valuemax="100"
    :aria-valuenow="valueNow"
    @pointerdown.self="pageToward"
  >
    <div
      class="thumb"
      :style="thumbStyle"
      @pointerdown="startDrag"
      @pointermove="moveDrag"
      @lostpointercapture="drag = null"
    />
  </div>
</template>

<style scoped>
.canvas-scrollbar {
  --thickness: v-bind("`${THICKNESS}px`");
  --offset: v-bind("`${offset}px`");
  position: absolute;
  user-select: none;
  touch-action: none;
}
.horizontal {
  right: var(--thickness);
  bottom: 0;
  left: var(--offset);
  height: var(--thickness);
}
.vertical {
  top: var(--offset);
  right: 0;
  bottom: var(--thickness);
  width: var(--thickness);
}
.thumb {
  position: absolute;
  border: 3px solid transparent;
  border-radius: 6px;
  background: var(--text-secondary);
  background-clip: padding-box;
  opacity: 0.45;
}
.horizontal .thumb {
  height: 100%;
}
.vertical .thumb {
  width: 100%;
}
.thumb:hover,
.is-dragging .thumb {
  border-width: 2px;
  opacity: 0.8;
}
</style>
