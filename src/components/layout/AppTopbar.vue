<script setup lang="ts">
import { ArrowLeft, Download, PanelLeft, PanelRight, Redo2, Share2, Undo2 } from "lucide-vue-next";

export interface CollaboratorAvatar {
  id: string;
  initials: string;
  name: string;
  color: string;
}

withDefaults(
  defineProps<{
    title: string;
    dirty?: boolean;
    leftCollapsed: boolean;
    rightCollapsed: boolean;
    canEdit?: boolean;
    canUndo?: boolean;
    canRedo?: boolean;
    isShared?: boolean;
    collaborators?: CollaboratorAvatar[];
  }>(),
  {
    dirty: false,
    canEdit: true,
    canUndo: false,
    canRedo: false,
    isShared: false,
    collaborators: () => [],
  }
);

const emit = defineEmits<{
  (e: "go-home"): void;
  (e: "toggle-left"): void;
  (e: "toggle-right"): void;
  (e: "undo"): void;
  (e: "redo"): void;
  (e: "share"): void;
  (e: "export"): void;
}>();
</script>

<template>
  <header
    class="flex h-[52px] shrink-0 items-center gap-3 border-b border-[var(--border-default)] bg-[var(--bg-app)] px-3 text-[var(--text-primary)]"
  >
    <!-- Trái: Home + Toggle Left Sidebar + Divider + Undo/Redo -->
    <div class="flex shrink-0 items-center gap-1.5">
      <button
        type="button"
        title="Về Trang chủ"
        aria-label="Về Trang chủ"
        class="inline-flex h-[30px] cursor-pointer items-center gap-1.5 rounded-md border border-[var(--border-default)] px-2 text-xs font-medium transition hover:bg-[var(--bg-surface)]"
        @click="emit('go-home')"
      >
        <ArrowLeft class="h-3.5 w-3.5" />
        <span class="hidden sm:inline">Trang chủ</span>
      </button>

      <button
        type="button"
        :title="leftCollapsed ? 'Mở thanh công cụ' : 'Thu gọn thanh công cụ'"
        :aria-label="leftCollapsed ? 'Mở thanh công cụ' : 'Thu gọn thanh công cụ'"
        :aria-pressed="!leftCollapsed"
        class="inline-flex h-[30px] w-[30px] cursor-pointer items-center justify-center rounded-md border border-transparent text-[var(--text-secondary)] transition hover:border-[var(--border-default)] hover:bg-[var(--bg-surface)] hover:text-[var(--text-primary)]"
        @click="emit('toggle-left')"
      >
        <PanelLeft class="h-4 w-4" />
      </button>

      <span class="mx-0.5 h-[18px] w-px shrink-0 bg-[var(--border-default)]" aria-hidden="true" />

      <button
        type="button"
        title="Hoàn tác"
        aria-label="Hoàn tác"
        :disabled="!canEdit || !canUndo"
        class="inline-flex h-[30px] w-[30px] cursor-pointer items-center justify-center rounded-md border border-transparent text-[var(--text-secondary)] transition hover:border-[var(--border-default)] hover:bg-[var(--bg-surface)] hover:text-[var(--text-primary)] disabled:cursor-not-allowed disabled:opacity-40 disabled:hover:border-transparent disabled:hover:bg-transparent"
        @click="emit('undo')"
      >
        <Undo2 class="h-3.5 w-3.5" />
      </button>

      <button
        type="button"
        title="Làm lại"
        aria-label="Làm lại"
        :disabled="!canEdit || !canRedo"
        class="inline-flex h-[30px] w-[30px] cursor-pointer items-center justify-center rounded-md border border-transparent text-[var(--text-secondary)] transition hover:border-[var(--border-default)] hover:bg-[var(--bg-surface)] hover:text-[var(--text-primary)] disabled:cursor-not-allowed disabled:opacity-40 disabled:hover:border-transparent disabled:hover:bg-transparent"
        @click="emit('redo')"
      >
        <Redo2 class="h-3.5 w-3.5" />
      </button>
    </div>

    <!-- Giữa: tên tệp đang mở -->
    <div class="flex min-w-0 flex-1 items-center gap-1.5">
      <h1 class="truncate text-sm font-semibold" :title="title">{{ title }}</h1>
      <span
        v-if="dirty"
        role="img"
        title="Chưa lưu"
        aria-label="Chưa lưu"
        class="h-1.5 w-1.5 shrink-0 rounded-full bg-[var(--accent-primary)]"
      />
    </div>

    <!-- Phải: Avatar stack tối giản + Share + Export + Toggle Right Sidebar -->
    <div class="flex shrink-0 items-center gap-2">
      <div
        v-if="collaborators.length > 0"
        class="flex items-center -space-x-1.5"
        aria-label="Cộng tác viên đang trực tuyến"
      >
        <span
          v-for="person in collaborators"
          :key="person.id"
          :title="person.name"
          :aria-label="person.name"
          class="inline-flex h-7 w-7 shrink-0 items-center justify-center rounded-full border-2 border-[var(--bg-app)] text-[10px] font-semibold text-white"
          :style="{ backgroundColor: person.color }"
        >
          {{ person.initials }}
        </span>
      </div>

      <button
        type="button"
        :title="isShared ? 'Quản lý chia sẻ P2P' : 'Chia sẻ tệp qua P2P'"
        class="inline-flex h-[30px] cursor-pointer items-center gap-1.5 rounded-md bg-[var(--primary)] px-2.5 text-xs font-medium text-[var(--primary-fg)] transition hover:opacity-90"
        @click="emit('share')"
      >
        <Share2 class="h-3.5 w-3.5" />
        <span>Chia sẻ</span>
        <span
          v-if="isShared"
          class="ml-0.5 h-1.5 w-1.5 rounded-full bg-[var(--success)]"
          aria-hidden="true"
        />
      </button>

      <button
        type="button"
        title="Xuất PDF / .fsd"
        class="inline-flex h-[30px] cursor-pointer items-center gap-1.5 rounded-md border border-[var(--border-default)] px-2.5 text-xs font-medium transition hover:bg-[var(--bg-surface)]"
        @click="emit('export')"
      >
        <Download class="h-3.5 w-3.5 text-[var(--text-secondary)]" />
        <span class="hidden lg:inline">Export</span>
      </button>

      <button
        type="button"
        :title="rightCollapsed ? 'Mở bảng thuộc tính' : 'Thu gọn bảng thuộc tính'"
        :aria-label="rightCollapsed ? 'Mở bảng thuộc tính' : 'Thu gọn bảng thuộc tính'"
        :aria-pressed="!rightCollapsed"
        class="inline-flex h-[30px] w-[30px] cursor-pointer items-center justify-center rounded-md border border-[var(--border-default)] text-[var(--text-secondary)] transition hover:bg-[var(--bg-surface)] hover:text-[var(--text-primary)]"
        @click="emit('toggle-right')"
      >
        <PanelRight class="h-4 w-4" />
      </button>
    </div>
  </header>
</template>
