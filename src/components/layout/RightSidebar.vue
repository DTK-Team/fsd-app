<script setup lang="ts">
import { computed, ref, type Component } from "vue";
import { History, Layers, SlidersHorizontal } from "lucide-vue-next";
import type { BoardMeta } from "@fsd/contract";
import { formatDateTime } from "../../lib/format";
import ResizableAside from "./ResizableAside.vue";
import { useLocale } from "../../composables/useLocale";

const { locale, t } = useLocale();

export type SidebarTab = "properties" | "layers" | "history";

const props = defineProps<{
  board: BoardMeta;
  collapsed: boolean;
  selectedCount: number;
  activeTab?: SidebarTab;
}>();

const emit = defineEmits<{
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
const currentIndex = computed(() => TABS.value.findIndex((tab) => tab.key === currentTab.value));
</script>

<template>
  <ResizableAside
    v-if="!collapsed"
    side="right"
    :default-width="300"
    :min-width="260"
    :max-width="520"
  >
    <div
      class="@container relative grid h-10 shrink-0 grid-cols-3 items-center gap-1 border-b border-[var(--border-default)] px-2"
      role="tablist"
      aria-label="Bảng bên phải"
    >
      <!-- Nền của tab đang chọn trượt giữa 3 cột bằng nhau (px-2 = 16px, hai gap-1 = 8px). Thanh hẹp thì chỉ
           còn icon để chữ không tràn khỏi cột. -->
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
        :title="tab.title ?? tab.label"
        :aria-selected="currentTab === tab.key"
        class="relative inline-flex h-7 min-w-0 cursor-pointer items-center justify-center gap-1 rounded-md px-1 text-xs transition-colors duration-350 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--accent-primary)]"
        :class="
          currentTab === tab.key
            ? 'font-semibold text-[var(--text-primary)]'
            : 'font-medium text-[var(--text-secondary)] hover:text-[var(--text-primary)]'
        "
        @click="currentTab = tab.key"
      >
        <component :is="tab.icon" class="h-3.5 w-3.5 shrink-0" aria-hidden="true" />
        <span class="truncate @max-[272px]:sr-only">{{ tab.label }}</span>
      </button>
    </div>

    <div v-if="currentTab === 'layers'" class="min-h-0 flex-1">
      <slot name="layers" />
    </div>
    <div v-else-if="currentTab === 'history'" class="min-h-0 flex-1">
      <slot name="history" />
    </div>
    <div v-else class="min-h-0 flex-1 overflow-y-auto overscroll-contain">
      <!-- Khi chưa chọn khối nào: thông tin Board + Phiên bản gọn -->
      <div v-if="selectedCount === 0" class="space-y-3.5 p-3.5">
        <div class="space-y-1">
          <p
            class="text-[11px] font-semibold tracking-wider text-[var(--text-secondary)] uppercase"
          >
            {{ t("sidebar.boardInfo") }}
          </p>
          <p class="text-sm font-semibold">{{ board.title }}</p>
          <p class="text-xs text-[var(--text-secondary)]">
            {{ t("sidebar.updated") }}: {{ formatDateTime(board.updatedAt, locale) }}
          </p>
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
  </ResizableAside>
</template>
