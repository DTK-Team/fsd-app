<script setup lang="ts">
import { ref, type Component } from "vue";
import { Grid3x3, Layers, SlidersHorizontal } from "lucide-vue-next";
import type { BoardMeta } from "@drawteam/contract";
import { formatDateTime } from "../../lib/format";

defineProps<{
  board: BoardMeta;
  collapsed: boolean;
  selectedCount: number;
  gridVisible: boolean;
}>();

const emit = defineEmits<{ (e: "toggle-grid"): void }>();

type SidebarTab = "properties" | "layers";
const activeTab = ref<SidebarTab>("properties");
const TABS: { key: SidebarTab; label: string; icon: Component }[] = [
  { key: "properties", label: "Properties", icon: SlidersHorizontal },
  { key: "layers", label: "Layers", icon: Layers },
];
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
        :aria-selected="activeTab === tab.key"
        class="inline-flex h-7 cursor-pointer items-center gap-1.5 rounded-md px-2 text-xs transition"
        :class="
          activeTab === tab.key
            ? 'bg-[var(--bg-canvas)] font-semibold text-[var(--text-primary)]'
            : 'font-medium text-[var(--text-secondary)] hover:text-[var(--text-primary)]'
        "
        @click="activeTab = tab.key"
      >
        <component :is="tab.icon" class="h-3.5 w-3.5" />
        {{ tab.label }}
      </button>
    </div>

    <div v-if="activeTab === 'layers'" class="min-h-0 flex-1">
      <slot name="layers" />
    </div>
    <div v-else class="min-h-0 flex-1 overflow-y-auto">
      <!-- Khi chưa chọn khối nào: thông tin Board + nút gạt Lưới -->
      <div v-if="selectedCount === 0" class="space-y-4 p-4">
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

        <div class="border-t border-[var(--border-default)] pt-4">
          <p
            class="mb-2 text-[11px] font-semibold tracking-wider text-[var(--text-secondary)] uppercase"
          >
            Hiển thị Canvas
          </p>
          <div
            class="flex items-center justify-between rounded-lg border border-[var(--border-default)] bg-[var(--bg-surface)] px-3 py-2"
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
      </div>

      <slot v-else />
    </div>
  </aside>
</template>
