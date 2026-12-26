<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, ref, watch } from "vue";
import {
  AlertCircle,
  ArrowLeft,
  CheckCircle2,
  CloudCheck,
  CloudOff,
  Download,
  History,
  PanelLeft,
  PanelRight,
  Redo2,
  RefreshCw,
  Share2,
  Undo2,
  WifiOff,
} from "lucide-vue-next";

export type AutoSaveState = "saved" | "saving" | "error";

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
    snapshotsOpen?: boolean;
    autoSaveState?: AutoSaveState;
    lastSavedAt?: string | null;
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
    snapshotsOpen: false,
    autoSaveState: "saved",
    lastSavedAt: null,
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
  (e: "toggle-snapshots"): void;
  (e: "rename", nextTitle: string): void;
}>();

const editingTitle = ref(false);
const draftTitle = ref("");
const titleInputRef = ref<HTMLInputElement | null>(null);
const isComposing = ref(false);
const offlinePopoverOpen = ref(false);
const offlineWrapRef = ref<HTMLElement | null>(null);
const autoSavePopoverOpen = ref(false);
const autoSaveWrapRef = ref<HTMLElement | null>(null);
let cancelRenameRequested = false;
let pendingEnterCommit = false;
let pendingCommitTimer: ReturnType<typeof setTimeout> | null = null;

function closeOfflinePopover(): void {
  offlinePopoverOpen.value = false;
}

function closeAutoSavePopover(): void {
  autoSavePopoverOpen.value = false;
}

function toggleOfflinePopover(): void {
  const next = !offlinePopoverOpen.value;
  offlinePopoverOpen.value = next;
  if (next) closeAutoSavePopover();
}

function toggleAutoSavePopover(): void {
  const next = !autoSavePopoverOpen.value;
  autoSavePopoverOpen.value = next;
  if (next) closeOfflinePopover();
}

function handlePopoverDocPointerDown(event: PointerEvent): void {
  const target = event.target as Node | null;
  if (offlinePopoverOpen.value && !(target && offlineWrapRef.value?.contains(target))) {
    closeOfflinePopover();
  }
  if (autoSavePopoverOpen.value && !(target && autoSaveWrapRef.value?.contains(target))) {
    closeAutoSavePopover();
  }
}

function handlePopoverDocKeydown(event: KeyboardEvent): void {
  if (event.key === "Escape") {
    closeOfflinePopover();
    closeAutoSavePopover();
  }
}

const anyPopoverOpen = computed(() => offlinePopoverOpen.value || autoSavePopoverOpen.value);

watch(anyPopoverOpen, (open) => {
  if (open) {
    document.addEventListener("pointerdown", handlePopoverDocPointerDown);
    document.addEventListener("keydown", handlePopoverDocKeydown);
  } else {
    document.removeEventListener("pointerdown", handlePopoverDocPointerDown);
    document.removeEventListener("keydown", handlePopoverDocKeydown);
  }
});

watch(
  () => props.isOffline,
  (offline) => {
    if (!offline) closeOfflinePopover();
  }
);

const autoSaveMeta = computed(() => {
  const scopeLabel = props.isShared ? "Team Space" : "Local";
  if (props.autoSaveState === "saving") {
    return {
      icon: RefreshCw,
      spinning: true,
      iconClass: "text-[var(--accent-primary)]",
      badgeClass: "bg-[var(--accent-soft)] text-[var(--accent-primary)]",
      title: props.isShared ? "Đang đồng bộ…" : "Đang tự động lưu…",
      description: props.isShared
        ? "Đang ghi thay đổi vào nhật ký cục bộ và gửi cho nhóm."
        : "Đang tự động ghi thay đổi vào tệp trên máy.",
      scopeLabel,
      ariaLabel: props.isShared
        ? "Đang tự động lưu và đồng bộ Team Space"
        : "Đang tự động lưu trên máy",
    };
  }
  if (props.autoSaveState === "error") {
    return {
      icon: AlertCircle,
      spinning: false,
      iconClass: "text-[var(--danger)]",
      badgeClass: "bg-[var(--danger-soft)] text-[var(--danger)]",
      title: "Lưu tự động gặp lỗi",
      description: "Thử lưu thủ công (Ctrl/Cmd+S) hoặc kiểm tra quyền ghi tệp.",
      scopeLabel,
      ariaLabel: "Lưu tự động gặp lỗi — nhấn để xem chi tiết",
    };
  }
  if (props.isShared && props.isOffline) {
    return {
      icon: CloudOff,
      spinning: false,
      iconClass: "text-[var(--warning)]",
      badgeClass: "bg-[var(--warning-soft)] text-[var(--warning)]",
      title: "Đã lưu cục bộ (chờ mạng)",
      description: "Mọi thay đổi vẫn được tự lưu trên máy và sẽ tự đồng bộ khi có mạng lại.",
      scopeLabel,
      ariaLabel: "Đã lưu cục bộ, đang chờ mạng để đồng bộ Team Space",
    };
  }
  if (props.isShared) {
    return {
      icon: CloudCheck,
      spinning: false,
      iconClass: "text-[var(--success)]",
      badgeClass: "bg-[var(--success-soft)] text-[var(--success)]",
      title: "Đã lưu & đồng bộ",
      description: "Tự động lưu WAL tức thì, nén snapshot mỗi 3 giây và đồng bộ P2P.",
      scopeLabel,
      ariaLabel: "Đã tự động lưu và đồng bộ Team Space",
    };
  }
  return {
    icon: CheckCircle2,
    spinning: false,
    iconClass: "text-[var(--success)]",
    badgeClass: "bg-[var(--success-soft)] text-[var(--success)]",
    title: "Đã tự động lưu",
    description: "Mọi thay đổi tự động lưu trên máy sau 300 ms.",
    scopeLabel,
    ariaLabel: "Đã tự động lưu trên máy",
  };
});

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

onBeforeUnmount(() => {
  clearPendingCommitTimer();
  document.removeEventListener("pointerdown", handlePopoverDocPointerDown);
  document.removeEventListener("keydown", handlePopoverDocKeydown);
});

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
    class="relative flex h-[52px] shrink-0 items-center gap-3 border-b border-[var(--border-default)] bg-[var(--bg-app)] px-3 text-[var(--text-primary)]"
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
        title="Chưa lưu tệp .fsd"
        aria-label="Chưa lưu tệp .fsd"
        class="h-1.5 w-1.5 shrink-0 rounded-full bg-[var(--accent-primary)]"
      />

      <div ref="autoSaveWrapRef" class="group shrink-0 sm:relative">
        <button
          type="button"
          :aria-expanded="autoSavePopoverOpen"
          aria-haspopup="true"
          :aria-label="autoSaveMeta.ariaLabel"
          :title="autoSaveMeta.title"
          class="inline-flex h-[26px] w-[26px] cursor-pointer items-center justify-center rounded-md transition hover:bg-[var(--bg-surface)] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--accent-primary)]"
          :class="autoSaveMeta.iconClass"
          @click="toggleAutoSavePopover"
        >
          <component
            :is="autoSaveMeta.icon"
            class="h-3.5 w-3.5"
            :class="autoSaveMeta.spinning ? 'animate-spin motion-reduce:animate-none' : ''"
            aria-hidden="true"
          />
        </button>

        <div
          role="status"
          aria-live="polite"
          class="absolute left-3 right-3 top-[calc(100%+6px)] z-50 rounded-xl border border-[var(--border-default)] bg-[var(--bg-elevated)] p-3 text-left shadow-[0_12px_32px_-8px_rgba(9,9,11,0.22)] transition sm:left-0 sm:right-auto sm:top-[calc(100%+8px)] sm:w-[272px]"
          :class="
            autoSavePopoverOpen
              ? 'pointer-events-auto translate-y-0 opacity-100'
              : 'pointer-events-none -translate-y-1 opacity-0 group-hover:pointer-events-auto group-hover:translate-y-0 group-hover:opacity-100 group-focus-within:pointer-events-auto group-focus-within:translate-y-0 group-focus-within:opacity-100'
          "
        >
          <div class="flex items-start gap-2.5">
            <span
              class="mt-0.5 flex h-6 w-6 shrink-0 items-center justify-center rounded-md"
              :class="autoSaveMeta.badgeClass"
            >
              <component
                :is="autoSaveMeta.icon"
                class="h-3.5 w-3.5"
                :class="autoSaveMeta.spinning ? 'animate-spin motion-reduce:animate-none' : ''"
                aria-hidden="true"
              />
            </span>
            <div class="min-w-0 flex-1">
              <div class="flex items-center justify-between gap-2">
                <p
                  class="truncate text-[12.5px] font-semibold leading-4 text-[var(--text-primary)]"
                >
                  {{ autoSaveMeta.title }}
                </p>
                <span
                  class="shrink-0 rounded-full border border-[var(--border-default)] bg-[var(--bg-surface)] px-1.5 py-0.5 text-[10px] font-medium leading-none text-[var(--text-secondary)]"
                >
                  {{ autoSaveMeta.scopeLabel }}
                </span>
              </div>
              <p class="mt-1 text-[11.5px] leading-relaxed text-[var(--text-secondary)]">
                {{ autoSaveMeta.description }}
              </p>
              <p
                v-if="lastSavedAt"
                class="mt-1.5 text-[11px] tabular-nums text-[var(--text-secondary)]/85"
              >
                Cập nhật lúc {{ lastSavedAt }}
              </p>
            </div>
          </div>
        </div>
      </div>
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

      <div v-if="isOffline" ref="offlineWrapRef" class="group relative shrink-0">
        <button
          type="button"
          :aria-expanded="offlinePopoverOpen"
          aria-haspopup="true"
          aria-label="Đang offline — xem chi tiết"
          class="relative inline-flex h-[30px] w-[30px] cursor-pointer items-center justify-center rounded-md border border-[var(--warning)]/35 bg-[var(--warning-soft)] text-[var(--warning)] transition hover:border-[var(--warning)]/60 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--warning)]"
          @click="toggleOfflinePopover"
        >
          <WifiOff class="h-3.5 w-3.5" aria-hidden="true" />
          <span
            class="absolute -right-0.5 -top-0.5 h-2 w-2 rounded-full bg-[var(--warning)] ring-2 ring-[var(--bg-app)]"
            aria-hidden="true"
          />
        </button>

        <div
          role="status"
          class="absolute right-0 top-[calc(100%+8px)] z-50 w-64 rounded-xl border border-[var(--border-default)] bg-[var(--bg-elevated)] p-3 text-left shadow-[0_12px_32px_-8px_rgba(9,9,11,0.22)] transition"
          :class="
            offlinePopoverOpen
              ? 'pointer-events-auto translate-y-0 opacity-100'
              : 'pointer-events-none -translate-y-1 opacity-0 group-hover:pointer-events-auto group-hover:translate-y-0 group-hover:opacity-100 group-focus-within:pointer-events-auto group-focus-within:translate-y-0 group-focus-within:opacity-100'
          "
        >
          <div class="flex items-start gap-2.5">
            <span
              class="mt-0.5 flex h-6 w-6 shrink-0 items-center justify-center rounded-md bg-[var(--warning-soft)] text-[var(--warning)]"
            >
              <WifiOff class="h-3.5 w-3.5" aria-hidden="true" />
            </span>
            <div class="min-w-0">
              <p class="text-[12.5px] font-semibold leading-4 text-[var(--text-primary)]">
                Đang offline
              </p>
              <p class="mt-1 text-[11.5px] leading-relaxed text-[var(--text-secondary)]">
                Thay đổi vẫn được lưu cục bộ và sẽ tự hợp nhất khi có mạng lại.
              </p>
            </div>
          </div>
        </div>
      </div>

      <button
        type="button"
        title="Lịch sử phiên bản (Snapshot)"
        aria-label="Lịch sử phiên bản (Snapshot)"
        :aria-expanded="snapshotsOpen"
        class="inline-flex h-[30px] w-[30px] cursor-pointer items-center justify-center rounded-md border transition focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--accent-primary)]"
        :class="
          snapshotsOpen
            ? 'border-[var(--accent-primary)]/40 bg-[var(--accent-soft)] text-[var(--accent-primary)]'
            : 'border-[var(--border-default)] text-[var(--text-secondary)] hover:bg-[var(--bg-surface)] hover:text-[var(--text-primary)]'
        "
        @click="emit('toggle-snapshots')"
      >
        <History class="h-4 w-4" aria-hidden="true" />
      </button>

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
