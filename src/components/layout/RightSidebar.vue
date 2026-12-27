<script setup lang="ts">
import { computed, ref, type Component } from "vue";
import { Grid3x3, History, Layers, SlidersHorizontal } from "lucide-vue-next";
import type { BoardMeta } from "@drawteam/contract";
import { formatDateTime } from "../../lib/format";

export type SidebarTab = "properties" | "layers" | "history";

const props = defineProps<{
  board: BoardMeta;
  collapsed: boolean;
  selectedCount: number;
  gridVisible: boolean;
  activeTab?: SidebarTab;
}>();

const emit = defineEmits<{
  (e: "toggle-grid"): void;
  (e: "update:activeTab", tab: SidebarTab): void;
}>();

const internalTab = ref<SidebarTab>("properties");
const currentTab = computed<SidebarTab>({
  get: () => props.activeTab ?? internalTab.value,
  set: (tab) => {
    internalTab.value = tab;
    emit("update:activeTab", tab);
  },
});

const TABS: { key: SidebarTab; label: string; title?: string; icon: Component }[] = [
  { key: "properties", label: "Properties", icon: SlidersHorizontal },
  { key: "layers", label: "Layers", icon: Layers },
  { key: "history", label: "History", title: "Lịch sử phiên bản (Snapshot)", icon: History },
];
const currentIndex = computed(() => TABS.findIndex((tab) => tab.key === currentTab.value));
</script>

<template>
  <aside
    v-if="!collapsed"
    class="flex w-[300px] shrink-0 flex-col border-l border-[var(--border-default)] bg-[var(--bg-app)]"
  >
    <div
      class="relative flex h-10 shrink-0 items-center gap-1 border-b border-[var(--border-default)] px-2"
      role="tablist"
      aria-label="Bảng bên phải"
    >
      <!-- Nền của tab đang chọn: một khối trượt giữa 3 tab (px-2 = 16px, hai gap-1 = 8px). -->
      <span
        class="pointer-events-none absolute inset-y-0 left-2 my-auto h-7 w-[calc((100%-24px)/3)] rounded-md bg-[var(--bg-canvas)] transition-transform duration-350 ease-in-out motion-reduce:transition-none"
        :style="{ transform: `translateX(calc(${currentIndex} * (100% + 4px)))` }"
        aria-hidden="true"
      />
      <button
        v-for="tab in TABS"
        :key="tab.key"
        type="button"
        role="tab"
        :title="tab.title"
        :aria-selected="currentTab === tab.key"
        class="relative inline-flex h-7 flex-1 cursor-pointer items-center justify-center gap-1.5 rounded-md px-2 text-xs transition-colors duration-350 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--accent-primary)]"
        :class="
          currentTab === tab.key
            ? 'font-semibold text-[var(--text-primary)]'
            : 'font-medium text-[var(--text-secondary)] hover:text-[var(--text-primary)]'
        "
        @click="currentTab = tab.key"
      >
        <component :is="tab.icon" class="h-3.5 w-3.5 shrink-0" aria-hidden="true" />
        <span class="truncate">{{ tab.label }}</span>
      </button>
    </div>

    <div v-if="currentTab === 'layers'" class="min-h-0 flex-1">
      <slot name="layers" />
    </div>
    <div v-else-if="currentTab === 'history'" class="min-h-0 flex-1">
      <slot name="history" />
    </div>
    <div v-else class="min-h-0 flex-1 overflow-y-auto overscroll-contain">
      <!-- Khi chưa chọn khối nào: thông tin Board + nút gạt Lưới + Phiên bản gọn -->
      <div v-if="selectedCount === 0" class="space-y-3.5 p-3.5">
        <div class="space-y-1">
          <p
            class="text-[11px] font-semibold tracking-wider text-[var(--text-secondary)] uppercase"
          >
            Thông tin Board
          </p>
          <p class="text-sm font-semibold">{{ board.title }}</p>
          <p class="text-xs text-[var(--text-secondary)]">
            Cập nhật: {{ formatDateTime(board.updatedAt) }}
          </p>
        </div>

        <div class="border-t border-[var(--border-default)] pt-3.5">
          <p
            class="mb-2 text-[11px] font-semibold tracking-wider text-[var(--text-secondary)] uppercase"
          >
            Hiển thị Canvas
          </p>
          <div
            class="flex items-center justify-between rounded-lg bg-[var(--bg-surface)] px-3 py-2"
          >
            <span class="inline-flex items-center gap-2 text-xs font-medium">
              <Grid3x3 class="h-4 w-4 text-[var(--text-secondary)]" />
              Grid
            </span>
            <button
              type="button"
              role="switch"
              :aria-checked="gridVisible"
              class="relative inline-flex h-5 w-9 cursor-pointer items-center rounded-full transition"
              :class="gridVisible ? 'bg-[var(--accent-primary)]' : 'bg-[var(--border-strong)]'"
              @click="emit('toggle-grid')"
            >
              <span
                class="inline-block h-3.5 w-3.5 transform rounded-full bg-white transition"
                :class="gridVisible ? 'translate-x-4.5' : 'translate-x-1'"
              />
            </button>
          </div>
        </div>

        <div
          v-if="$slots['snapshots-compact']"
          class="border-t border-[var(--border-default)] pt-3.5"
        >
          <slot name="snapshots-compact" />
        </div>
      </div>

      <slot v-else />
    </div>
  </aside>
</template>
