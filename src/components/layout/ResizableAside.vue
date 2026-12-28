<script setup lang="ts">
import { ref } from "vue";

const props = defineProps<{
  /** Thanh nằm bên nào của canvas; mép kéo nằm ở phía giáp canvas. */
  side: "left" | "right";
  defaultWidth: number;
  minWidth: number;
  maxWidth: number;
}>();

const KEY_STEP = 16;
const MAX_WINDOW_SHARE = 0.4; // hai thanh không được nuốt hết canvas
const storageKey = `fsd.sidebar.${props.side}`;
/** Kéo sang phải làm thanh trái rộng ra nhưng làm thanh phải hẹp lại. */
const direction = props.side === "left" ? 1 : -1;

function clamp(value: number) {
  const max = Math.min(props.maxWidth, window.innerWidth * MAX_WINDOW_SHARE);
  return Math.round(Math.max(props.minWidth, Math.min(value, max)));
}

function readStored() {
  try {
    const value = Number(localStorage.getItem(storageKey));
    return value > 0 ? clamp(value) : props.defaultWidth;
  } catch {
    return props.defaultWidth; // trình duyệt chặn localStorage
  }
}

const width = ref(readStored());
let drag: { x: number; width: number } | null = null;

function save() {
  try {
    localStorage.setItem(storageKey, String(width.value));
  } catch {
    // Không lưu được thì chỉ mất độ rộng đã chỉnh ở lần mở sau.
  }
}

function onPointerDown(e: PointerEvent) {
  if (e.button !== 0) return;
  e.preventDefault(); // không bôi đen chữ trong lúc kéo
  (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
  drag = { x: e.clientX, width: width.value };
}

function onPointerMove(e: PointerEvent) {
  if (drag) width.value = clamp(drag.width + (e.clientX - drag.x) * direction);
}

function endDrag() {
  if (!drag) return;
  drag = null;
  save();
}

function resize(next: number) {
  width.value = clamp(next);
  save();
}
</script>

<template>
  <aside
    class="relative flex max-w-[40vw] shrink-0 flex-col border-[var(--border-default)] bg-[var(--bg-app)]"
    :class="side === 'left' ? 'border-r' : 'border-l'"
    :style="{ width: `${width}px` }"
  >
    <slot />
    <div
      role="separator"
      aria-orientation="vertical"
      :aria-label="side === 'left' ? 'Đổi độ rộng thanh trái' : 'Đổi độ rộng thanh phải'"
      :aria-valuenow="width"
      :aria-valuemin="minWidth"
      :aria-valuemax="maxWidth"
      tabindex="0"
      title="Kéo để đổi độ rộng · nhấp đúp để về mặc định"
      class="absolute inset-y-0 z-20 w-2 cursor-col-resize touch-none transition-colors outline-none hover:bg-[var(--accent-primary)]/30 focus-visible:bg-[var(--accent-primary)]/50 active:bg-[var(--accent-primary)]/50"
      :class="side === 'left' ? '-right-1' : '-left-1'"
      @pointerdown="onPointerDown"
      @pointermove="onPointerMove"
      @pointerup="endDrag"
      @pointercancel="endDrag"
      @dblclick="resize(defaultWidth)"
      @keydown.left.prevent.stop="resize(width - KEY_STEP * direction)"
      @keydown.right.prevent.stop="resize(width + KEY_STEP * direction)"
    />
  </aside>
</template>
