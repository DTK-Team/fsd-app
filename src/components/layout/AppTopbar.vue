<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, ref, watch } from "vue";
import { ArrowLeft, Download, PanelLeft, PanelRight, Redo2, Share2, Undo2 } from "lucide-vue-next";

export interface CollaboratorAvatar {
  id: string;
  initials: string;
  name: string;
  color: string;
}

const props = withDefaults(
  defineProps<{
    title: string;
    dirty?: boolean;
    leftCollapsed: boolean;
    rightCollapsed: boolean;
    canEdit?: boolean;
    renamable?: boolean;
    canUndo?: boolean;
    canRedo?: boolean;
    isShared?: boolean;
    isOffline?: boolean;
    collaborators?: CollaboratorAvatar[];
  }>(),
  {
    dirty: false,
    canEdit: true,
    renamable: true,
    canUndo: false,
    canRedo: false,
    isShared: false,
    isOffline: false,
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
  (e: "rename", nextTitle: string): void;
}>();

const editingTitle = ref(false);
const draftTitle = ref("");
const titleInputRef = ref<HTMLInputElement | null>(null);
const isComposing = ref(false);
let cancelRenameRequested = false;
let pendingEnterCommit = false;
let pendingCommitTimer: ReturnType<typeof setTimeout> | null = null;

const hasFsdSuffix = computed(() => /\.fsd$/i.test(props.title));
const baseTitle = computed(() =>
  props.title
    .trim()
    .replace(/\.fsd$/i, "")
    .trim()
);
const canRenameNow = computed(() => props.canEdit && props.renamable);

function clearPendingCommitTimer(): void {
  if (pendingCommitTimer) {
    clearTimeout(pendingCommitTimer);
    pendingCommitTimer = null;
  }
}

onBeforeUnmount(clearPendingCommitTimer);

watch(
  () => props.canEdit,
  (editable) => {
    if (!editable && editingTitle.value) {
      cancelEditingTitle();
    }
  }
);

async function startEditingTitle(): Promise<void> {
  if (!canRenameNow.value) return;
  clearPendingCommitTimer();
  cancelRenameRequested = false;
  pendingEnterCommit = false;
  isComposing.value = false;
  draftTitle.value = baseTitle.value;
  editingTitle.value = true;
  await nextTick();
  titleInputRef.value?.focus();
  titleInputRef.value?.select();
}

function cancelEditingTitle(): void {
  clearPendingCommitTimer();
  pendingEnterCommit = false;
  isComposing.value = false;
  cancelRenameRequested = true;
  editingTitle.value = false;
}

function commitEditingTitle(): void {
  clearPendingCommitTimer();
  pendingEnterCommit = false;
  if (!editingTitle.value) return;
  if (cancelRenameRequested) {
    cancelRenameRequested = false;
    return;
  }
  // Đọc trực tiếp DOM value để không mất âm tiết tiếng Việt vừa gõ khi v-model chưa flush.
  const rawValue = titleInputRef.value?.value ?? draftTitle.value;
  const next = rawValue
    .trim()
    .replace(/\.fsd$/i, "")
    .trim();
  isComposing.value = false;
  editingTitle.value = false;
  if (!next || next === baseTitle.value) return;
  emit("rename", next);
}

function onCompositionStart(): void {
  isComposing.value = true;
}

function onCompositionEnd(): void {
  isComposing.value = false;
  if (pendingEnterCommit) {
    clearPendingCommitTimer();
    pendingEnterCommit = false;
    void nextTick(() => commitEditingTitle());
  }
}

function onRenameKeydown(e: KeyboardEvent): void {
  if (e.key === "Escape") {
    e.preventDefault();
    cancelEditingTitle();
    return;
  }
  const isEnter = e.key === "Enter" || e.code === "Enter" || e.code === "NumpadEnter";
  if (!isEnter) return;

  if (e.isComposing || isComposing.value || e.keyCode === 229) {
    // Để bộ gõ IME chốt chữ xong rồi mới commit ở compositionend (hoặc fallback ngắn).
    pendingEnterCommit = true;
    clearPendingCommitTimer();
    pendingCommitTimer = setTimeout(() => {
      if (pendingEnterCommit) {
        commitEditingTitle();
      }
    }, 60);
    return;
  }

  e.preventDefault();
  commitEditingTitle();
}

function onSubmitRename(): void {
  if (isComposing.value) {
    pendingEnterCommit = true;
    clearPendingCommitTimer();
    pendingCommitTimer = setTimeout(() => {
      if (pendingEnterCommit) {
        commitEditingTitle();
      }
    }, 60);
    return;
  }
  commitEditingTitle();
}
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
        class="inline-flex h-[30px] w-[30px] cursor-pointer items-center justify-center rounded-md border border-[var(--border-default)] text-[var(--text-primary)] transition hover:bg-[var(--bg-surface)]"
        @click="emit('go-home')"
      >
        <ArrowLeft class="h-4 w-4" />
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

    <!-- Giữa: tên tệp đang mở (nhấn để sửa trực tiếp) -->
    <div class="flex min-w-0 flex-1 items-center gap-1.5">
      <form
        v-if="editingTitle"
        class="inline-flex min-w-0 max-w-[360px] flex-1 items-center rounded-md border border-[var(--accent-primary)] bg-[var(--bg-surface)] px-2 py-0.5"
        @submit.prevent="onSubmitRename"
      >
        <input
          ref="titleInputRef"
          v-model="draftTitle"
          type="text"
          aria-label="Đổi tên tệp"
          class="min-w-0 flex-1 bg-transparent text-sm font-semibold text-[var(--text-primary)] outline-none"
          @compositionstart="onCompositionStart"
          @compositionend="onCompositionEnd"
          @keydown.stop="onRenameKeydown"
          @blur="commitEditingTitle"
        />
        <span
          v-if="hasFsdSuffix"
          class="shrink-0 select-none text-sm font-medium text-[var(--text-secondary)]"
          >.fsd</span
        >
      </form>
      <button
        v-else-if="canRenameNow"
        type="button"
        :title="`${title} — Nhấn để đổi tên`"
        aria-label="Nhấn để đổi tên tệp"
        class="max-w-full cursor-text truncate rounded-md px-1.5 py-0.5 text-left text-sm font-semibold transition hover:bg-[var(--bg-surface)] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--accent-primary)]"
        @click="startEditingTitle"
      >
        {{ title }}
      </button>
      <h1 v-else class="truncate px-1.5 py-0.5 text-sm font-semibold" :title="title">
        {{ title }}
      </h1>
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
          class="ml-0.5 h-1.5 w-1.5 rounded-full"
          :class="isOffline ? 'bg-amber-400' : 'bg-[var(--success)]'"
          :title="isOffline ? 'Đang mất kết nối với thành viên khác' : 'Đã kết nối phòng P2P'"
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
