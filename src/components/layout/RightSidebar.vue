<script setup lang="ts">
import { computed, ref, type Component } from "vue";
import { Grid3x3, History, Layers, SlidersHorizontal } from "lucide-vue-next";
import type { BoardMeta } from "@drawteam/contract";
import { formatDateTime } from "../../lib/format";
import { useLocale } from "../../composables/useLocale";

const { t } = useLocale();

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

const TABS = computed<{ key: SidebarTab; label: string; title?: string; icon: Component }[]>(() => [
  { key: "properties", label: t("sidebar.properties"), icon: SlidersHorizontal },
  { key: "layers", label: t("sidebar.layers"), icon: Layers },
  {
    key: "history",
    label: t("sidebar.history"),
    title: t("sidebar.historyTitle"),
    icon: History,
  },
]);
</script>

<template>
  <aside
    v-if="!collapsed"
    class="flex w-[300px] shrink-0 flex-col border-l border-[var(--border-default)] bg-[var(--bg-app)]"
  >
    <div
      class="flex h-10 shrink-0 items-center gap-1 border-b border-[var(--border-default)] px-2"
      role="tablist"
      aria-label="Bảng bên phải"
    >
      <button
        v-for="tab in TABS"
        :key="tab.key"
        type="button"
        role="tab"
        :title="tab.title"
        :aria-selected="currentTab === tab.key"
        class="inline-flex h-7 flex-1 cursor-pointer items-center justify-center gap-1.5 rounded-md px-2 text-xs transition focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--accent-primary)]"
        :class="
          currentTab === tab.key
            ? 'bg-[var(--bg-canvas)] font-semibold text-[var(--text-primary)]'
            : 'font-medium text-[var(--text-secondary)] hover:bg-[var(--bg-surface)] hover:text-[var(--text-primary)]'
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
            {{ t("sidebar.boardInfo") }}
          </p>
          <p class="text-sm font-semibold">{{ board.title }}</p>
          <p class="text-xs text-[var(--text-secondary)]">
            {{ t("sidebar.updated") }}: {{ formatDateTime(board.updatedAt) }}
          </p>
        </div>

        <div class="border-t border-[var(--border-default)] pt-3.5">
          <p
            class="mb-2 text-[11px] font-semibold tracking-wider text-[var(--text-secondary)] uppercase"
          >
            {{ t("sidebar.canvasDisplay") }}
          </p>
          <div
            class="flex items-center justify-between rounded-lg bg-[var(--bg-surface)] px-3 py-2"
          >
            <span class="inline-flex items-center gap-2 text-xs font-medium">
              <Grid3x3 class="h-4 w-4 text-[var(--text-secondary)]" />
              {{ t("sidebar.grid") }}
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
