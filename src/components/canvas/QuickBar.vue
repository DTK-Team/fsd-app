<script setup lang="ts">
import { computed, ref } from "vue";
import { Blocks, ChevronUp, Plus, X } from "lucide-vue-next";
import type { BlockPreset } from "../../lib/canvas/blocks/parts";
import { QUICK_SLOT_MAX, quickKeyLabel } from "../../lib/canvas/quickBar";
import { DRAG_DATA_TYPE } from "../../lib/canvas/tokens";
import { useDismiss } from "../../composables/useDismiss";
import BlockThumbnail from "../toolbar/BlockThumbnail.vue";
import ComponentPalette from "../toolbar/ComponentPalette.vue";
import CanvasContextMenu, { type MenuItem } from "./CanvasContextMenu.vue";

const props = defineProps<{
  blocks: readonly BlockPreset[];
  activeId: string | null;
  collapsed: boolean;
}>();
const emit = defineEmits<{
  (e: "select", index: number): void;
  /** `index` null: thêm ô mới ở cuối. */
  (e: "assign", index: number | null, blockId: string): void;
  (e: "remove", index: number): void;
  (e: "toggle-collapsed"): void;
}>();

type Target = number | "add";

const rootRef = ref<HTMLDivElement | null>(null);
const barRef = ref<HTMLDivElement | null>(null);
const picking = ref<Target | null>(null);
const dropTarget = ref<Target | null>(null);
const menu = ref<{ x: number; y: number; index: number } | null>(null);

/** Thu gọn: chỉ còn ô đang cầm, để biết phím vừa bấm là khối nào. */
const visibleSlots = computed(() =>
  props.blocks
    .map((block, index) => ({ block, index }))
    .filter(({ block }) => !props.collapsed || block.id === props.activeId)
);
const isFull = computed(() => props.blocks.length >= QUICK_SLOT_MAX);
const pickerTitle = computed(() => {
  if (picking.value === null) return "";
  return picking.value === "add"
    ? `Thêm khối cho phím ${quickKeyLabel(props.blocks.length)}`
    : `Đổi khối ở phím ${quickKeyLabel(picking.value)}`;
});
const MENU_ITEMS: MenuItem[] = [
  { id: "change", label: "Đổi khối khác" },
  { id: "remove", label: "Gỡ khỏi thanh", danger: true, separatorBefore: true },
];

const closePicker = () => (picking.value = null);
useDismiss(
  computed(() => picking.value !== null),
  rootRef,
  closePicker
);

const toIndex = (target: Target) => (target === "add" ? null : target);

function togglePicker(target: Target) {
  picking.value = picking.value === target ? null : target;
}

function toggleCollapsed() {
  closePicker();
  emit("toggle-collapsed");
}

function pick(blockId: string) {
  if (picking.value !== null) emit("assign", toIndex(picking.value), blockId);
  closePicker();
}

function onMenuAction(id: string) {
  const index = menu.value?.index;
  menu.value = null;
  if (index === undefined) return;
  if (id === "change") picking.value = index;
  else emit("remove", index);
}

// ---------- Kéo thả: từ thư viện vào thanh, đổi chỗ giữa các ô, hoặc từ ô ra canvas ----------
function onDragStart(e: DragEvent, blockId: string) {
  if (!e.dataTransfer) return;
  e.dataTransfer.setData(DRAG_DATA_TYPE, blockId);
  e.dataTransfer.effectAllowed = "copy";
}

function onDragOver(e: DragEvent, target: Target) {
  if (!e.dataTransfer?.types.includes(DRAG_DATA_TYPE)) return;
  e.preventDefault();
  dropTarget.value = target;
}

function onDragLeave(e: DragEvent) {
  if (!barRef.value?.contains(e.relatedTarget as Node | null)) dropTarget.value = null;
}

function onDrop(e: DragEvent, target: Target) {
  e.preventDefault();
  dropTarget.value = null;
  const blockId = e.dataTransfer?.getData(DRAG_DATA_TYPE);
  if (blockId) emit("assign", toIndex(target), blockId);
}

/** Thanh dài quá canvas thì lăn chuột cuộn chính nó, còn lại để canvas cuộn như thường. */
function onWheel(e: WheelEvent) {
  const el = barRef.value;
  if (el && !e.ctrlKey && !e.metaKey && el.scrollHeight > el.clientHeight) e.stopPropagation();
}
</script>

<template>
  <div
    ref="rootRef"
    class="pointer-events-none absolute right-5 bottom-20 z-10 flex items-start gap-2 text-[var(--text-primary)]"
    :style="{ top: 'calc(1rem + var(--ruler-offset, 0px))' }"
  >
    <section
      v-if="picking !== null"
      class="pointer-events-auto flex h-[460px] max-h-full w-72 flex-col overflow-hidden rounded-xl border border-[var(--border-default)] bg-[var(--bg-elevated)] shadow-lg"
      :aria-label="pickerTitle"
      @wheel.stop
    >
      <header class="flex shrink-0 items-center justify-between py-1.5 pr-1.5 pl-3">
        <h2 class="text-xs font-semibold">{{ pickerTitle }}</h2>
        <button
          type="button"
          aria-label="Đóng"
          class="inline-flex h-7 w-7 cursor-pointer items-center justify-center rounded-md text-[var(--text-secondary)] transition hover:bg-[var(--bg-canvas)] hover:text-[var(--text-primary)]"
          @click="closePicker"
        >
          <X class="h-3.5 w-3.5" />
        </button>
      </header>
      <ComponentPalette
        class="min-h-0 flex-1"
        can-edit
        hint="Nhấn vào khối để đưa lên thanh"
        @add-block="pick"
      />
    </section>

    <div
      class="pointer-events-auto relative flex max-h-full flex-col rounded-2xl border border-[var(--border-default)] bg-[var(--bg-elevated)] shadow-lg"
    >
      <div
        ref="barRef"
        class="quick-bar flex min-h-0 flex-col gap-2 overflow-y-auto rounded-2xl p-2 pb-4"
        role="toolbar"
        aria-label="Khối nhanh"
        aria-orientation="vertical"
        @wheel="onWheel"
        @dragover="onDragOver($event, 'add')"
        @dragleave="onDragLeave"
        @drop.stop="onDrop($event, 'add')"
      >
        <TransitionGroup name="slot">
          <div
            v-for="{ block, index } in visibleSlots"
            :key="block.id"
            class="group relative h-12 shrink-0"
            @dragover.stop="onDragOver($event, index)"
            @drop.stop="onDrop($event, index)"
            @contextmenu.prevent.stop="menu = { x: $event.clientX, y: $event.clientY, index }"
          >
            <button
              type="button"
              draggable="true"
              :title="`${block.label} (${quickKeyLabel(index)})`"
              :aria-label="block.label"
              :aria-keyshortcuts="quickKeyLabel(index)"
              :aria-pressed="activeId === block.id"
              class="flex h-12 w-12 cursor-pointer items-center justify-center rounded-xl border transition"
              :class="
                dropTarget === index || activeId === block.id
                  ? 'border-[var(--accent-primary)] bg-[var(--accent-soft)]'
                  : 'border-[var(--border-default)] bg-[var(--bg-app)] hover:border-[var(--border-strong)] hover:bg-[var(--bg-surface)]'
              "
              @click="emit('select', index)"
              @dragstart="onDragStart($event, block.id)"
            >
              <BlockThumbnail :block="block" compact />
              <span
                class="absolute -top-1 -left-1 inline-flex h-4 w-4 items-center justify-center rounded-md border text-[9px] leading-none font-semibold"
                :class="
                  activeId === block.id
                    ? 'border-[var(--accent-solid)] bg-[var(--accent-solid)] text-white'
                    : 'border-[var(--border-strong)] bg-[var(--bg-elevated)] text-[var(--text-secondary)]'
                "
              >
                {{ quickKeyLabel(index) }}
              </span>
            </button>
            <button
              type="button"
              :aria-label="`Gỡ ${block.label}`"
              title="Gỡ khỏi thanh"
              class="absolute -top-1 -right-1 inline-flex h-4 w-4 cursor-pointer items-center justify-center rounded-full bg-[var(--primary)] text-[var(--primary-fg)] opacity-0 transition group-hover:opacity-100 focus-visible:opacity-100"
              @click="emit('remove', index)"
            >
              <X class="h-2.5 w-2.5" :stroke-width="3" />
            </button>
          </div>

          <button
            v-if="collapsed && visibleSlots.length === 0"
            key="expand"
            type="button"
            title="Mở rộng thanh khối nhanh"
            aria-label="Mở rộng thanh khối nhanh"
            class="inline-flex h-12 w-12 shrink-0 cursor-pointer items-center justify-center rounded-xl border transition"
            :class="
              dropTarget === 'add'
                ? 'border-[var(--accent-primary)] bg-[var(--accent-soft)] text-[var(--accent-primary)]'
                : 'border-[var(--border-default)] text-[var(--text-secondary)] hover:border-[var(--border-strong)] hover:text-[var(--text-primary)]'
            "
            @mousedown.prevent
            @click="toggleCollapsed"
          >
            <Blocks class="h-4 w-4" />
          </button>

          <span
            v-if="!collapsed && blocks.length > 0 && !isFull"
            key="separator"
            class="mx-1.5 h-px shrink-0 bg-[var(--border-default)]"
            aria-hidden="true"
          />
          <button
            v-if="!collapsed && !isFull"
            key="add"
            type="button"
            title="Thêm khối: nhấn để chọn, hoặc kéo khối từ bên trái vào đây"
            aria-label="Thêm khối"
            :aria-expanded="picking === 'add'"
            class="inline-flex h-12 w-12 shrink-0 cursor-pointer items-center justify-center rounded-xl border border-dashed transition"
            :class="
              dropTarget === 'add' || picking === 'add'
                ? 'border-[var(--accent-primary)] bg-[var(--accent-soft)] text-[var(--accent-primary)]'
                : 'border-[var(--border-strong)] text-[var(--text-secondary)] hover:border-[var(--accent-primary)] hover:text-[var(--accent-primary)]'
            "
            @click="togglePicker('add')"
          >
            <Plus class="h-4 w-4" />
          </button>
        </TransitionGroup>
      </div>
      <!-- Nằm vắt ngang mép dưới của thanh, nên đặt ngoài vùng cuộn. -->
      <button
        type="button"
        :title="collapsed ? 'Mở rộng' : 'Thu gọn (phím số vẫn dùng được)'"
        :aria-label="collapsed ? 'Mở rộng' : 'Thu gọn'"
        :aria-expanded="!collapsed"
        class="absolute -bottom-2.5 left-1/2 inline-flex h-5 w-8 -translate-x-1/2 cursor-pointer items-center justify-center rounded-full border border-[var(--border-strong)] bg-[var(--bg-elevated)] text-[var(--text-secondary)] shadow-sm transition hover:border-[var(--accent-primary)] hover:text-[var(--accent-primary)]"
        @mousedown.prevent
        @click="toggleCollapsed"
      >
        <ChevronUp
          class="h-3.5 w-3.5 transition-transform duration-350"
          :class="{ 'rotate-180': collapsed }"
        />
      </button>
    </div>

    <CanvasContextMenu
      v-if="menu"
      class="pointer-events-auto"
      :x="menu.x"
      :y="menu.y"
      :items="MENU_ITEMS"
      @action="onMenuAction"
      @close="menu = null"
    />
  </div>
</template>

<style scoped>
.quick-bar {
  scrollbar-width: none;
}

/* Ô co giãn chiều cao để khung thanh chạy theo; margin âm nuốt luôn khoảng gap-2 của ô đó. */
.slot-enter-active,
.slot-leave-active {
  transition:
    height 0.35s ease,
    margin 0.35s ease,
    opacity 0.3s ease,
    transform 0.35s ease;
}

.slot-enter-from,
.slot-leave-to {
  height: 0;
  margin-bottom: -0.5rem;
  opacity: 0;
  transform: scale(0.6);
}

.slot-leave-active {
  pointer-events: none;
}

@media (prefers-reduced-motion: reduce) {
  .slot-enter-active,
  .slot-leave-active {
    transition: none;
  }
}
</style>
