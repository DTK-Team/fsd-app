<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, ref, watch } from "vue";
import {
  AlertCircle,
  ArrowLeft,
  CheckCircle2,
  Cloud,
  CloudOff,
  Download,
  Eye,
  PanelLeft,
  PanelRight,
  Redo2,
  RefreshCw,
  Share2,
  Undo2,
  WifiOff,
} from "lucide-vue-next";
import { useLocale } from "../../composables/useLocale";

const { t } = useLocale();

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
    readOnlyReason?: "view" | "kicked" | "conflict";
    canUndo?: boolean;
    canRedo?: boolean;
    renamable?: boolean;
    isShared?: boolean;
    isOffline?: boolean;
    autoSaveState?: AutoSaveState;
    lastSavedAt?: string | null;
    collaborators?: CollaboratorAvatar[];
  }>(),
  {
    dirty: false,
    canEdit: true,
    readOnlyReason: "view",
    canUndo: false,
    canRedo: false,
    renamable: true,
    isShared: false,
    isOffline: false,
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
const justSavedPulse = ref(false);
let savedPulseTimer: ReturnType<typeof setTimeout> | null = null;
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
      showDot: false,
      dotClass: "bg-[var(--accent-primary)]",
      triggerClass: "text-[var(--accent-text)] hover:bg-[var(--text-primary)]/[0.06]",
      openTriggerClass: "bg-[var(--text-primary)]/[0.08]",
      badgeClass: "bg-[var(--accent-soft)] text-[var(--accent-text)]",
      title: props.isShared ? t("topbar.syncing") : t("topbar.saving"),
      description: props.isShared ? t("topbar.savingDescShared") : t("topbar.savingDescLocal"),
      modeLabel: props.isShared ? "WAL · P2P" : "Local",
      scopeLabel,
      ariaLabel: props.isShared ? t("topbar.syncing") : t("topbar.saving"),
    };
  }
  if (props.autoSaveState === "error") {
    return {
      icon: AlertCircle,
      spinning: false,
      showDot: false,
      dotClass: "bg-[var(--danger)]",
      triggerClass: "text-[var(--danger-text)] hover:bg-[var(--text-primary)]/[0.06]",
      openTriggerClass: "bg-[var(--text-primary)]/[0.08]",
      badgeClass: "bg-[var(--danger-soft)] text-[var(--danger-text)]",
      title: t("topbar.saveError"),
      description: t("topbar.saveErrorDesc"),
      modeLabel: "Error",
      scopeLabel,
      ariaLabel: t("topbar.saveError"),
    };
  }
  if (props.isShared && props.isOffline) {
    return {
      icon: CloudOff,
      spinning: false,
      showDot: false,
      dotClass: "bg-[var(--warning)]",
      triggerClass: "text-[var(--warning-text)] hover:bg-[var(--text-primary)]/[0.06]",
      openTriggerClass: "bg-[var(--text-primary)]/[0.08]",
      badgeClass: "bg-[var(--warning-soft)] text-[var(--warning-text)]",
      title: t("topbar.savedLocal"),
      description: t("topbar.savedLocalOfflineDesc"),
      modeLabel: "WAL · Offline",
      scopeLabel,
      ariaLabel: t("topbar.savedLocal"),
    };
  }
  if (props.isShared) {
    return {
      icon: Cloud,
      spinning: false,
      showDot: true,
      dotClass: "bg-[var(--success)]",
      triggerClass:
        "text-[var(--text-secondary)] hover:bg-[var(--text-primary)]/[0.06] hover:text-[var(--text-primary)]",
      openTriggerClass: "bg-[var(--text-primary)]/[0.08] text-[var(--text-primary)]",
      badgeClass: "bg-[var(--bg-surface)] text-[var(--text-primary)]",
      title: t("topbar.savedSynced"),
      description: t("topbar.savedSyncedDesc"),
      modeLabel: "WAL · P2P",
      scopeLabel,
      ariaLabel: t("topbar.savedSynced"),
    };
  }
  return {
    icon: CheckCircle2,
    spinning: false,
    showDot: false,
    dotClass: "bg-[var(--success)]",
    triggerClass:
      "text-[var(--success-text)] hover:bg-[var(--success-soft)] hover:text-[var(--success-text)]",
    openTriggerClass: "bg-[var(--success-soft)] text-[var(--success-text)]",
    badgeClass: "bg-[var(--success-soft)] text-[var(--success-text)]",
    title: t("topbar.autoSaved"),
    description: t("topbar.autoSavedDesc"),
    modeLabel: "Auto-save · 300 ms",
    scopeLabel,
    ariaLabel: t("topbar.autoSaved"),
  };
});

function clearSavedPulseTimer(): void {
  if (savedPulseTimer) {
    clearTimeout(savedPulseTimer);
    savedPulseTimer = null;
  }
}

watch(
  () => [props.autoSaveState, props.isShared] as const,
  ([state, shared], [prevState]) => {
    if (shared || state !== "saved") {
      clearSavedPulseTimer();
      justSavedPulse.value = false;
      return;
    }
    if (prevState === "saving") {
      clearSavedPulseTimer();
      justSavedPulse.value = true;
      savedPulseTimer = setTimeout(() => {
        justSavedPulse.value = false;
        savedPulseTimer = null;
      }, 700);
    }
  }
);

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
  clearSavedPulseTimer();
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
  if (next === baseTitle.value) return;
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
    class="relative flex h-12 shrink-0 items-center justify-between gap-2 border-b border-[var(--border-default)] bg-[var(--bg-app)] px-2.5 text-[var(--text-primary)] sm:gap-3 sm:px-3"
  >
    <!-- Trái: Home + Divider + Toggle Left + Undo/Redo segmented group -->
    <div class="flex shrink-0 items-center gap-1">
      <button
        type="button"
        title="Về Trang chủ"
        aria-label="Về Trang chủ"
        class="inline-flex h-8 w-8 cursor-pointer items-center justify-center rounded-lg text-[var(--text-secondary)] transition hover:bg-[var(--text-primary)]/[0.06] hover:text-[var(--text-primary)] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--accent-primary)]"
        @click="emit('go-home')"
      >
        <ArrowLeft class="h-4 w-4" :stroke-width="1.8" aria-hidden="true" />
      </button>

      <div class="mx-0.5 hidden h-4 w-px bg-[var(--border-default)] sm:block" aria-hidden="true" />

      <button
        type="button"
        :title="leftCollapsed ? 'Mở thanh công cụ' : 'Thu gọn thanh công cụ'"
        :aria-label="leftCollapsed ? 'Mở thanh công cụ' : 'Thu gọn thanh công cụ'"
        :aria-pressed="!leftCollapsed"
        class="inline-flex h-8 w-8 cursor-pointer items-center justify-center rounded-lg transition focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--accent-primary)]"
        :class="
          !leftCollapsed
            ? 'bg-[var(--text-primary)]/[0.06] text-[var(--text-primary)] hover:bg-[var(--text-primary)]/[0.09]'
            : 'text-[var(--text-secondary)] hover:bg-[var(--text-primary)]/[0.06] hover:text-[var(--text-primary)]'
        "
        @click="emit('toggle-left')"
      >
        <PanelLeft class="h-4 w-4" :stroke-width="1.75" aria-hidden="true" />
      </button>

      <div
        class="ml-0.5 hidden items-center rounded-lg border border-[var(--border-default)]/80 bg-[var(--bg-surface)]/75 p-0.5 sm:inline-flex"
        role="group"
        aria-label="Lịch sử chỉnh sửa"
      >
        <button
          type="button"
          title="Hoàn tác (Ctrl/Cmd+Z)"
          aria-label="Hoàn tác"
          :disabled="!canEdit || !canUndo"
          class="inline-flex h-6.5 w-7 cursor-pointer items-center justify-center rounded-md text-[var(--text-secondary)] transition hover:bg-[var(--bg-app)] hover:text-[var(--text-primary)] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--accent-primary)] disabled:cursor-not-allowed disabled:opacity-35 disabled:hover:bg-transparent"
          @click="emit('undo')"
        >
          <Undo2 class="h-3.5 w-3.5" :stroke-width="1.8" aria-hidden="true" />
        </button>

        <button
          type="button"
          title="Làm lại (Ctrl/Cmd+Shift+Z)"
          aria-label="Làm lại"
          :disabled="!canEdit || !canRedo"
          class="inline-flex h-6.5 w-7 cursor-pointer items-center justify-center rounded-md text-[var(--text-secondary)] transition hover:bg-[var(--bg-app)] hover:text-[var(--text-primary)] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--accent-primary)] disabled:cursor-not-allowed disabled:opacity-35 disabled:hover:bg-transparent"
          @click="emit('redo')"
        >
          <Redo2 class="h-3.5 w-3.5" :stroke-width="1.8" aria-hidden="true" />
        </button>
      </div>
    </div>

    <!-- Giữa: tên tệp đang mở + trạng thái lưu -->
    <div class="flex min-w-0 flex-1 items-center gap-1.5 sm:pl-1">
      <form
        v-if="editingTitle"
        class="inline-flex min-w-0 max-w-[360px] flex-1 items-center rounded-lg border border-[var(--accent-primary)] bg-[var(--bg-surface)] px-2.5 py-1 ring-2 ring-[var(--accent-primary)]/15"
        @submit.prevent="onSubmitRename"
      >
        <input
          ref="titleInputRef"
          v-model="draftTitle"
          type="text"
          aria-label="Đổi tên tệp"
          class="min-w-0 flex-1 bg-transparent text-[13.5px] font-semibold tracking-[-0.015em] text-[var(--text-primary)] outline-none"
          @compositionstart="onCompositionStart"
          @compositionend="onCompositionEnd"
          @keydown.stop="onRenameKeydown"
          @blur="commitEditingTitle"
        />
        <span
          v-if="hasFsdSuffix"
          class="shrink-0 select-none text-[13.5px] font-medium text-[var(--text-secondary)]"
          >.fsd</span
        >
      </form>
      <button
        v-else-if="canRenameNow"
        type="button"
        :title="`${title} — Nhấn để đổi tên`"
        aria-label="Nhấn để đổi tên tệp"
        class="max-w-full cursor-text truncate rounded-lg border border-transparent px-2 py-1 text-left text-[13.5px] font-semibold tracking-[-0.015em] transition hover:border-[var(--border-default)] hover:bg-[var(--bg-surface)] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--accent-primary)]"
        @click="startEditingTitle"
      >
        {{ title }}
      </button>
      <h1
        v-else
        class="truncate px-2 py-1 text-[13.5px] font-semibold tracking-[-0.015em]"
        :title="title"
      >
        {{ title }}
      </h1>

      <span
        v-if="!canEdit && readOnlyReason === 'view'"
        role="status"
        title="Bạn đang ở chế độ chỉ xem — liên hệ chủ phòng nếu cần quyền chỉnh sửa"
        class="inline-flex h-6 shrink-0 items-center gap-1 whitespace-nowrap px-1 text-[11.5px] font-medium text-[var(--warning-text)]"
      >
        <Eye class="h-3.5 w-3.5 shrink-0" :stroke-width="1.8" aria-hidden="true" />
        <span>Chỉ xem</span>
      </span>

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
          aria-controls="autosave-status-popover"
          :aria-label="autoSaveMeta.ariaLabel"
          class="relative inline-flex h-7 cursor-pointer items-center justify-center gap-1.5 rounded-full px-1.5 transition-[background-color,color] duration-150 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--accent-primary)]"
          :class="[
            autoSaveMeta.triggerClass,
            autoSavePopoverOpen ? autoSaveMeta.openTriggerClass : '',
          ]"
          @click="toggleAutoSavePopover"
        >
          <span
            v-if="justSavedPulse"
            class="fsd-autosave-ring pointer-events-none absolute inset-0 rounded-full motion-reduce:hidden"
            aria-hidden="true"
          />
          <component
            :is="autoSaveMeta.icon"
            :key="`${autoSaveState}-${isShared}-${isOffline}`"
            class="relative h-3.5 w-3.5 shrink-0"
            :stroke-width="1.85"
            :class="[
              autoSaveMeta.spinning ? 'animate-spin motion-reduce:animate-none' : '',
              justSavedPulse ? 'fsd-autosave-pop motion-reduce:animate-none' : '',
            ]"
            aria-hidden="true"
          />
          <span
            v-if="autoSaveState !== 'saved' || isOffline"
            class="hidden text-[11px] font-medium leading-none md:inline"
          >
            {{
              autoSaveState === "saving"
                ? "Đang lưu"
                : autoSaveState === "error"
                  ? "Lỗi lưu"
                  : "Offline"
            }}
          </span>
          <span
            v-if="autoSaveMeta.showDot"
            class="absolute bottom-[4px] right-[4px] h-[6px] w-[6px] rounded-full ring-[1.5px] ring-[var(--bg-app)]"
            :class="autoSaveMeta.dotClass"
            aria-hidden="true"
          />
        </button>

        <div
          id="autosave-status-popover"
          role="status"
          aria-live="polite"
          class="absolute left-3 right-3 top-[calc(100%+6px)] z-50 rounded-xl border border-[var(--border-default)] bg-[var(--bg-elevated)] text-left shadow-[0_12px_32px_-10px_rgba(9,9,11,0.18),0_2px_8px_-2px_rgba(9,9,11,0.06)] transition duration-150 ease-out before:absolute before:inset-x-0 before:-top-2 before:h-2 before:content-[''] sm:left-0 sm:right-auto sm:top-[calc(100%+8px)] sm:w-[280px]"
          :class="
            autoSavePopoverOpen
              ? 'pointer-events-auto translate-y-0 opacity-100'
              : 'pointer-events-none -translate-y-1 opacity-0 group-hover:pointer-events-auto group-hover:translate-y-0 group-hover:opacity-100 group-focus-within:pointer-events-auto group-focus-within:translate-y-0 group-focus-within:opacity-100'
          "
        >
          <div class="flex items-start gap-3 p-3.5">
            <span
              class="relative mt-0.5 flex h-8 w-8 shrink-0 items-center justify-center rounded-lg"
              :class="autoSaveMeta.badgeClass"
            >
              <component
                :is="autoSaveMeta.icon"
                class="h-4 w-4"
                :stroke-width="1.75"
                :class="autoSaveMeta.spinning ? 'animate-spin motion-reduce:animate-none' : ''"
                aria-hidden="true"
              />
              <span
                v-if="autoSaveMeta.showDot"
                class="absolute bottom-[5px] right-[5px] h-[7px] w-[7px] rounded-full ring-[1.5px] ring-[var(--bg-surface)]"
                :class="autoSaveMeta.dotClass"
                aria-hidden="true"
              />
            </span>
            <div class="min-w-0 flex-1">
              <div class="flex items-center justify-between gap-2">
                <p
                  class="truncate text-[13px] font-semibold leading-5 tracking-[-0.01em] text-[var(--text-primary)]"
                >
                  {{ autoSaveMeta.title }}
                </p>
                <span
                  class="inline-flex shrink-0 items-center gap-1 rounded-full border border-[var(--border-default)] bg-[var(--bg-surface)] px-2 py-0.5 text-[10.5px] font-medium leading-none text-[var(--text-secondary)]"
                >
                  <span
                    class="h-1.5 w-1.5 rounded-full"
                    :class="autoSaveMeta.dotClass"
                    aria-hidden="true"
                  />
                  {{ autoSaveMeta.scopeLabel }}
                </span>
              </div>
              <p class="mt-1 text-[12px] leading-[1.45] text-[var(--text-secondary)]">
                {{ autoSaveMeta.description }}
              </p>
            </div>
          </div>

          <div
            class="flex items-center justify-between gap-2 rounded-b-xl border-t border-[var(--border-default)]/80 bg-[var(--bg-surface)]/60 px-3.5 py-2 text-[11px] text-[var(--text-secondary)]"
          >
            <span class="truncate">{{ autoSaveMeta.modeLabel }}</span>
            <span class="shrink-0 tabular-nums text-[var(--text-secondary)]/90">
              {{ lastSavedAt ? `Lúc ${lastSavedAt}` : "Tự động" }}
            </span>
          </div>
        </div>
      </div>
    </div>

    <!-- Phải: Avatar stack + Offline + Export + Share (primary) + Toggle Right -->
    <div class="flex shrink-0 items-center gap-1.5">
      <div
        v-if="collaborators.length > 0"
        class="mr-1 hidden items-center -space-x-1.5 sm:flex"
        aria-label="Cộng tác viên đang trực tuyến"
      >
        <span
          v-for="person in collaborators"
          :key="person.id"
          :title="person.name"
          :aria-label="person.name"
          class="inline-flex h-6.5 w-6.5 shrink-0 items-center justify-center rounded-full text-[10px] font-semibold text-white ring-2 ring-[var(--bg-app)]"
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
          class="inline-flex h-8 w-8 cursor-pointer items-center justify-center rounded-lg text-[var(--warning-text)] transition hover:bg-[var(--warning-soft)] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--warning)]"
          :class="offlinePopoverOpen ? 'bg-[var(--warning-soft)]' : ''"
          @click="toggleOfflinePopover"
        >
          <WifiOff class="h-4 w-4" :stroke-width="1.75" aria-hidden="true" />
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
              class="mt-0.5 flex h-6 w-6 shrink-0 items-center justify-center rounded-md bg-[var(--warning-soft)] text-[var(--warning-text)]"
            >
              <WifiOff class="h-3.5 w-3.5" aria-hidden="true" />
            </span>
            <div class="min-w-0">
              <p class="text-[12.5px] font-semibold leading-4 text-[var(--text-primary)]">
                {{ t("topbar.offline") }}
              </p>
              <p class="mt-1 text-[11.5px] leading-relaxed text-[var(--text-secondary)]">
                {{ t("topbar.offlineDesc") }}
              </p>
            </div>
          </div>
        </div>
      </div>

      <button
        type="button"
        title="Xuất tệp"
        aria-label="Xuất tệp"
        class="inline-flex h-8 cursor-pointer items-center justify-center gap-1.5 rounded-lg border border-transparent px-2 text-[12px] font-medium text-[var(--text-secondary)] transition hover:border-[var(--border-default)] hover:bg-[var(--bg-surface)] hover:text-[var(--text-primary)] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--accent-primary)] sm:px-2.5"
        @click="emit('export')"
      >
        <Download class="h-3.5 w-3.5" :stroke-width="1.8" aria-hidden="true" />
        <span class="hidden lg:inline">Export</span>
      </button>

      <button
        type="button"
        :title="
          isShared
            ? isOffline
              ? t('topbar.shareManageOffline')
              : t('topbar.shareManageOnline')
            : t('topbar.shareFile')
        "
        :aria-label="
          isShared
            ? isOffline
              ? t('topbar.shareManageOffline')
              : t('topbar.shareManageOnline')
            : t('topbar.shareFile')
        "
        class="relative inline-flex h-8 cursor-pointer items-center justify-center gap-1.5 rounded-lg px-2 text-[12px] font-semibold transition focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--accent-primary)] focus-visible:ring-offset-1 sm:px-3"
        :class="
          isShared && !isOffline
            ? 'border border-[var(--success)]/30 bg-[var(--success-soft)] text-[var(--success-text)] hover:border-[var(--success)]/45'
            : 'bg-[var(--primary)] text-[var(--primary-fg)] hover:opacity-90'
        "
        @click="emit('share')"
      >
        <span
          v-if="isShared && !isOffline"
          class="hidden h-1.5 w-1.5 shrink-0 rounded-full bg-[var(--success)] sm:inline-block"
          aria-hidden="true"
        />
        <Share2 class="h-3.5 w-3.5 shrink-0" :stroke-width="1.9" aria-hidden="true" />
        <span class="hidden sm:inline">{{ isShared ? "Đang chia sẻ" : "Chia sẻ" }}</span>
        <span
          v-if="isShared && !isOffline"
          class="absolute right-[3px] top-[3px] h-[6px] w-[6px] rounded-full bg-[var(--success)] ring-[1.5px] ring-[var(--bg-app)] sm:hidden"
          aria-hidden="true"
        />
      </button>

      <button
        type="button"
        :title="t('topbar.export')"
        :aria-label="t('topbar.export')"
        class="inline-flex h-[30px] cursor-pointer items-center gap-1.5 rounded-md px-2.5 text-xs font-medium text-[var(--text-secondary)] transition hover:bg-[var(--text-primary)]/[0.06] hover:text-[var(--text-primary)] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--accent-primary)]"
        @click="emit('export')"
      >
        <Download class="h-3.5 w-3.5" aria-hidden="true" />
        <span class="hidden lg:inline">{{ t("topbar.export") }}</span>
      </button>

      <div class="mx-0.5 hidden h-4 w-px bg-[var(--border-default)] sm:block" aria-hidden="true" />

      <button
        type="button"
        :title="rightCollapsed ? t('topbar.openProps') : t('topbar.closeProps')"
        :aria-label="rightCollapsed ? t('topbar.openProps') : t('topbar.closeProps')"
        :aria-pressed="!rightCollapsed"
        class="inline-flex h-8 w-8 cursor-pointer items-center justify-center rounded-lg transition focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--accent-primary)]"
        :class="
          !rightCollapsed
            ? 'bg-[var(--text-primary)]/[0.06] text-[var(--text-primary)] hover:bg-[var(--text-primary)]/[0.09]'
            : 'text-[var(--text-secondary)] hover:bg-[var(--text-primary)]/[0.06] hover:text-[var(--text-primary)]'
        "
        @click="emit('toggle-right')"
      >
        <PanelRight class="h-4 w-4" :stroke-width="1.75" aria-hidden="true" />
      </button>
    </div>
  </header>
</template>

<style scoped>
.fsd-autosave-pop {
  animation: fsd-autosave-pop 380ms cubic-bezier(0.22, 1, 0.36, 1) both;
}

.fsd-autosave-ring {
  background-color: var(--success-soft);
  box-shadow: inset 0 0 0 1px color-mix(in srgb, var(--success) 35%, transparent);
  animation: fsd-autosave-ring 680ms cubic-bezier(0.16, 1, 0.3, 1) both;
}

@keyframes fsd-autosave-pop {
  0% {
    opacity: 0.6;
    transform: scale(0.76);
  }
  55% {
    opacity: 1;
    transform: scale(1.12);
  }
  100% {
    opacity: 1;
    transform: scale(1);
  }
}

@keyframes fsd-autosave-ring {
  0% {
    opacity: 0.9;
    transform: scale(0.85);
  }
  100% {
    opacity: 0;
    transform: scale(1.22);
  }
}
</style>
