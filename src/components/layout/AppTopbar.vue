<script setup lang="ts">
import {
  ArrowLeft,
  Download,
  FilePlus,
  FolderOpen,
  Minus,
  PanelLeft,
  PanelRight,
  Plus,
  RotateCcw,
  Save,
  Share2,
} from "lucide-vue-next";

defineProps<{
  boardTitle: string;
  scale: number;
  leftCollapsed: boolean;
  rightCollapsed: boolean;
  canEdit: boolean;
}>();

const emit = defineEmits<{
  (e: "go-home"): void;
  (e: "toggle-left"): void;
  (e: "toggle-right"): void;
  (e: "toggle-can-edit"): void;
  (e: "create-new"): void;
  (e: "open-file"): void;
  (e: "save"): void;
  (e: "share"): void;
  (e: "export"): void;
  (e: "zoom-out"): void;
  (e: "zoom-in"): void;
  (e: "reset-view"): void;
}>();

const isDev = import.meta.env.DEV;
</script>

<template>
  <header
    class="flex h-14 shrink-0 items-center justify-between gap-3 border-b border-[var(--border-default)] bg-[var(--bg-app)] px-3 text-[var(--text-primary)]"
  >
    <!-- Trái: Về Home + Thu gọn Left Sidebar + Tên Board -->
    <div class="flex min-w-0 items-center gap-2">
      <button
        type="button"
        title="Về Trang chủ"
        class="inline-flex cursor-pointer items-center gap-1.5 rounded-md border border-[var(--border-default)] px-2.5 py-1.5 text-xs font-medium transition hover:bg-[var(--bg-surface)]"
        @click="emit('go-home')"
      >
        <ArrowLeft class="h-3.5 w-3.5" />
        <span class="hidden sm:inline">Trang chủ</span>
      </button>

      <button
        type="button"
        :title="leftCollapsed ? 'Mở thanh công cụ' : 'Thu gọn thanh công cụ'"
        :aria-pressed="!leftCollapsed"
        class="inline-flex h-8 w-8 cursor-pointer items-center justify-center rounded-md border border-[var(--border-default)] transition hover:bg-[var(--bg-surface)]"
        @click="emit('toggle-left')"
      >
        <PanelLeft class="h-4 w-4 text-[var(--text-secondary)]" />
      </button>

      <div class="flex min-w-0 items-center gap-2 pl-1">
        <img
          src="/brand/logo-light-bg.png"
          alt="DrawTeam"
          class="h-5 w-5 shrink-0 rounded-md border border-[var(--border-default)] object-contain"
        />
        <span class="truncate text-sm font-semibold" :title="boardTitle">{{ boardTitle }}</span>
        <span
          v-if="!canEdit"
          class="shrink-0 rounded-full bg-[var(--warning-soft)] px-2 py-0.5 text-[11px] font-medium text-[var(--warning)]"
        >
          Chỉ xem
        </span>
      </div>
    </div>

    <!-- Giữa: Cụm Zoom -->
    <div
      class="hidden items-center gap-1 rounded-md border border-[var(--border-default)] bg-[var(--bg-surface)] p-0.5 md:flex"
    >
      <button
        type="button"
        title="Thu nhỏ"
        class="inline-flex h-7 w-7 cursor-pointer items-center justify-center rounded hover:bg-[var(--bg-app)]"
        @click="emit('zoom-out')"
      >
        <Minus class="h-3.5 w-3.5" />
      </button>
      <span class="w-12 text-center text-xs font-medium tabular-nums">
        {{ Math.round(scale * 100) }}%
      </span>
      <button
        type="button"
        title="Phóng to"
        class="inline-flex h-7 w-7 cursor-pointer items-center justify-center rounded hover:bg-[var(--bg-app)]"
        @click="emit('zoom-in')"
      >
        <Plus class="h-3.5 w-3.5" />
      </button>
      <button
        type="button"
        title="Đặt lại góc nhìn (100%)"
        class="inline-flex h-7 w-7 cursor-pointer items-center justify-center rounded hover:bg-[var(--bg-app)]"
        @click="emit('reset-view')"
      >
        <RotateCcw class="h-3.5 w-3.5 text-[var(--text-secondary)]" />
      </button>
    </div>

    <!-- Phải: Công tắc dev phân quyền + Tạo mới / Mở / Lưu / Chia sẻ / Export -->
    <div class="flex shrink-0 items-center gap-1.5">
      <button
        v-if="isDev"
        type="button"
        title="Công tắc dev: thử chuyển quyền Can edit / Can view"
        class="cursor-pointer rounded-md border border-[var(--border-default)] px-2 py-1.5 text-xs font-medium transition hover:bg-[var(--bg-surface)]"
        :class="
          canEdit
            ? 'text-[var(--success)]'
            : 'border-[var(--warning)] bg-[var(--warning-soft)] text-[var(--warning)]'
        "
        @click="emit('toggle-can-edit')"
      >
        {{ canEdit ? "Can edit" : "Can view" }}
      </button>

      <button
        type="button"
        title="Tạo mới"
        class="inline-flex cursor-pointer items-center gap-1.5 rounded-md border border-[var(--border-default)] px-2.5 py-1.5 text-xs font-medium transition hover:bg-[var(--bg-surface)]"
        @click="emit('create-new')"
      >
        <FilePlus class="h-3.5 w-3.5 text-[var(--text-secondary)]" />
        <span class="hidden lg:inline">Tạo mới</span>
      </button>

      <button
        type="button"
        title="Mở file .fsd"
        class="inline-flex cursor-pointer items-center gap-1.5 rounded-md border border-[var(--border-default)] px-2.5 py-1.5 text-xs font-medium transition hover:bg-[var(--bg-surface)]"
        @click="emit('open-file')"
      >
        <FolderOpen class="h-3.5 w-3.5 text-[var(--text-secondary)]" />
        <span class="hidden lg:inline">Mở</span>
      </button>

      <button
        type="button"
        title="Lưu trang (Ctrl/Cmd+S)"
        class="inline-flex cursor-pointer items-center gap-1.5 rounded-md border border-[var(--border-default)] px-2.5 py-1.5 text-xs font-medium transition hover:bg-[var(--bg-surface)]"
        @click="emit('save')"
      >
        <Save class="h-3.5 w-3.5 text-[var(--text-secondary)]" />
        <span>Lưu</span>
      </button>

      <button
        type="button"
        title="Chia sẻ Team Space"
        class="inline-flex cursor-pointer items-center gap-1.5 rounded-md bg-[var(--primary)] px-2.5 py-1.5 text-xs font-medium text-[var(--primary-fg)] transition hover:opacity-90"
        @click="emit('share')"
      >
        <Share2 class="h-3.5 w-3.5" />
        <span>Chia sẻ</span>
      </button>

      <button
        type="button"
        title="Xuất PDF / PNG"
        class="inline-flex cursor-pointer items-center gap-1.5 rounded-md border border-[var(--border-default)] px-2.5 py-1.5 text-xs font-medium transition hover:bg-[var(--bg-surface)]"
        @click="emit('export')"
      >
        <Download class="h-3.5 w-3.5 text-[var(--text-secondary)]" />
        <span class="hidden xl:inline">Export</span>
      </button>

      <button
        type="button"
        :title="rightCollapsed ? 'Mở bảng thuộc tính' : 'Thu gọn bảng thuộc tính'"
        :aria-pressed="!rightCollapsed"
        class="inline-flex h-8 w-8 cursor-pointer items-center justify-center rounded-md border border-[var(--border-default)] transition hover:bg-[var(--bg-surface)]"
        @click="emit('toggle-right')"
      >
        <PanelRight class="h-4 w-4 text-[var(--text-secondary)]" />
      </button>
    </div>
  </header>
</template>
