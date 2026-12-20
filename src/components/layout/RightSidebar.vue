<script setup lang="ts">
import { Grid3x3, SlidersHorizontal } from "lucide-vue-next";
import type { BoardMeta } from "@drawteam/contract";
import { formatDateTime } from "../../lib/format";

defineProps<{
  board: BoardMeta;
  collapsed: boolean;
  selectedCount: number;
  gridVisible: boolean;
}>();

const emit = defineEmits<{ (e: "toggle-grid"): void }>();
</script>

<template>
  <aside
    v-if="!collapsed"
    class="flex w-[300px] shrink-0 flex-col border-l border-[var(--border-default)] bg-[var(--bg-app)]"
  >
    <div
      class="flex h-10 shrink-0 items-center justify-between border-b border-[var(--border-default)] px-3"
    >
      <span class="inline-flex items-center gap-1.5 text-xs font-semibold">
        <SlidersHorizontal class="h-3.5 w-3.5 text-[var(--text-secondary)]" />
        Thuộc tính
      </span>
      <span v-if="selectedCount > 0" class="text-[11px] text-[var(--text-secondary)]">
        Đang chọn {{ selectedCount }} khối
      </span>
    </div>

    <div class="min-h-0 flex-1 overflow-y-auto">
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
              Lưới nền (Grid)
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

        <p class="text-xs leading-relaxed text-[var(--text-secondary)]">
          Chọn một hoặc nhiều khối trên Canvas để chỉnh kích thước (X, Y, W, H) và giao diện (Fill,
          Stroke, Bo góc, Opacity, Chữ).
        </p>
      </div>

      <slot v-else />
    </div>
  </aside>
</template>
