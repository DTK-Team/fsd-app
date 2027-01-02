<script setup lang="ts">
import { computed, ref, type Component } from "vue";
import {
  ArrowUpRight,
  ChevronDown,
  Circle,
  Frame,
  Hand,
  MousePointer2,
  Slash,
  Square,
  Type,
} from "lucide-vue-next";
import { useDismiss } from "../../composables/useDismiss";
import { useLocale } from "../../composables/useLocale";
import { isDrawTool, TOOLS, type ToolId } from "../../lib/canvas/tools";

const { t } = useLocale();

const props = defineProps<{ tool: ToolId | null; scale: number; canEdit: boolean }>();
const emit = defineEmits<{
  (e: "select-tool", tool: ToolId): void;
  (e: "zoom-in"): void;
  (e: "zoom-out"): void;
  (e: "zoom-to", scale: number): void;
  (e: "zoom-fit"): void;
}>();

const TOOL_ICONS: Record<ToolId, Component> = {
  select: MousePointer2,
  hand: Hand,
  frame: Frame,
  rect: Square,
  ellipse: Circle,
  line: Slash,
  arrow: ArrowUpRight,
  text: Type,
};

const zoomLabel = computed(() => `${Math.round(props.scale * 100)}%`);
const menuRef = ref<HTMLDivElement | null>(null);
const menuOpen = ref(false);

const ZOOM_ITEMS = computed<{ label: string; run: () => void; separated?: boolean }[]>(() => [
  { label: t("toolbar.zoomIn"), run: () => emit("zoom-in") },
  { label: t("toolbar.zoomOut"), run: () => emit("zoom-out") },
  { label: "50%", run: () => emit("zoom-to", 0.5), separated: true },
  { label: "100%", run: () => emit("zoom-to", 1) },
  { label: "200%", run: () => emit("zoom-to", 2) },
  { label: t("toolbar.zoomFit"), run: () => emit("zoom-fit"), separated: true },
]);

function choose(run: () => void) {
  menuOpen.value = false;
  run();
}

useDismiss(menuOpen, menuRef, () => (menuOpen.value = false));
</script>

<template>
  <!-- mousedown.prevent: giữ focus ở canvas để phím tắt và phím Space vẫn hoạt động. -->
  <div
    class="absolute bottom-5 left-1/2 z-10 flex -translate-x-1/2 items-center gap-1 rounded-xl border border-[var(--border-default)] bg-[var(--bg-elevated)] p-1.5 text-[var(--text-primary)] shadow-lg"
    role="toolbar"
    :aria-label="t('toolbar.ariaLabel')"
    @mousedown.prevent
  >
    <button
      v-for="item in TOOLS"
      :key="item.id"
      type="button"
      :title="`${item.label} (${item.key})`"
      :aria-label="item.label"
      :aria-pressed="tool === item.id"
      class="inline-flex h-9 w-9 shrink-0 cursor-pointer items-center justify-center rounded-lg transition"
      :class="[
        tool === item.id
          ? 'bg-[var(--primary)] text-[var(--primary-fg)]'
          : 'text-[var(--text-secondary)] hover:bg-[var(--bg-canvas)] hover:text-[var(--text-primary)]',
        { 'opacity-40': !canEdit && isDrawTool(item.id) },
      ]"
      @click="emit('select-tool', item.id)"
    >
      <component :is="TOOL_ICONS[item.id]" class="h-4 w-4" />
    </button>

    <span class="mx-1 h-5 w-px shrink-0 bg-[var(--border-default)]" aria-hidden="true" />

    <div ref="menuRef" class="relative">
      <button
        type="button"
        title="Mức thu phóng (Ctrl + lăn chuột)"
        aria-haspopup="menu"
        :aria-expanded="menuOpen"
        class="inline-flex h-9 min-w-[72px] cursor-pointer items-center justify-center gap-1.5 rounded-lg px-2 text-xs font-semibold transition hover:bg-[var(--bg-canvas)]"
        @click="menuOpen = !menuOpen"
      >
        {{ zoomLabel }}
        <ChevronDown
          class="h-3.5 w-3.5 text-[var(--text-secondary)] transition-transform"
          :class="{ 'rotate-180': menuOpen }"
        />
      </button>
      <div
        v-if="menuOpen"
        role="menu"
        class="absolute right-0 bottom-full mb-3 w-48 rounded-lg border border-[var(--border-default)] bg-[var(--bg-elevated)] p-1 shadow-lg"
      >
        <template v-for="item in ZOOM_ITEMS" :key="item.label">
          <div v-if="item.separated" class="my-1 h-px bg-[var(--border-default)]" />
          <button
            type="button"
            role="menuitem"
            class="flex w-full cursor-pointer items-center rounded-md px-2.5 py-1.5 text-left text-xs hover:bg-[var(--bg-canvas)]"
            @click="choose(item.run)"
          >
            {{ item.label }}
          </button>
        </template>
      </div>
    </div>
  </div>
</template>
