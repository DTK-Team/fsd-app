<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from "vue";
import {
  AlertTriangle,
  ChevronRight,
  Clock,
  Eye,
  GitMerge,
  Loader2,
  Plus,
  RotateCcw,
  ShieldOff,
  Trash2,
  X,
} from "lucide-vue-next";
import type { SnapshotSummary } from "../../adapters/backendAdapter";
import { useLocale } from "../../composables/useLocale";
import type { InspectorReadOnlyReason } from "./PropertiesPanel.vue";

const { locale, t } = useLocale();

type FilterTab = "all" | "manual" | "auto";

interface SnapshotGroup {
  key: string;
  label: string;
  items: SnapshotSummary[];
}

const MAX_LABEL_LENGTH = 60;
const COUNTER_SHOW_THRESHOLD = 40;
const COMPACT_LIMIT = 4;

const props = withDefaults(
  defineProps<{
    snapshots: readonly SnapshotSummary[];
    canEdit: boolean;
    readOnlyReason?: InspectorReadOnlyReason;
    compact?: boolean;
    isShared?: boolean;
    loading?: boolean;
    creating?: boolean;
    restoringId?: string | null;
    deletingId?: string | null;
    error?: string | null;
  }>(),
  {
    readOnlyReason: "view",
    compact: false,
    isShared: false,
    loading: false,
    creating: false,
    restoringId: null,
    deletingId: null,
    error: null,
  }
);

const readOnlyNotice = computed(() => {
  if (props.readOnlyReason === "kicked") {
    return {
      title: t("snap.kickedTitle"),
      description: props.compact ? t("snap.kickedCompact") : t("snap.kickedFull"),
      icon: ShieldOff,
      cardClass:
        "border-[color-mix(in_srgb,var(--danger)_28%,transparent)] bg-[var(--danger-soft)]/80",
      iconClass: "text-[var(--danger-text)]",
      titleClass: "text-[var(--danger-text)]",
      descClass: "text-[var(--text-secondary)]",
      role: "alert" as const,
    };
  }
  if (props.readOnlyReason === "conflict") {
    return {
      title: t("snap.conflictTitle"),
      description: props.compact ? t("snap.conflictCompact") : t("snap.conflictFull"),
      icon: GitMerge,
      cardClass:
        "border-[color-mix(in_srgb,var(--warning)_32%,transparent)] bg-[var(--warning-soft)]/80",
      iconClass: "text-[var(--warning-text)]",
      titleClass: "text-[var(--warning-text)]",
      descClass: "text-[var(--text-secondary)]",
      role: "status" as const,
    };
  }
  return {
    title: t("snap.viewOnlyTitle"),
    description: props.compact ? t("snap.viewOnlyCompact") : t("snap.viewOnlyFull"),
    icon: Eye,
    cardClass: "border-[var(--border-default)] bg-[var(--bg-surface)]/75",
    iconClass: "text-[var(--text-secondary)]",
    titleClass: "text-[var(--text-primary)]",
    descClass: "text-[var(--text-secondary)]",
    role: "status" as const,
  };
});

const emit = defineEmits<{
  (e: "create", label: string | null): void;
  (e: "restore", snapshotId: string): void;
  (e: "delete", snapshotId: string): void;
  (e: "clear-error"): void;
  (e: "view-all"): void;
}>();

const labelInput = ref("");
const validationError = ref<string | null>(null);
const activeFilter = ref<FilterTab>("all");
const confirmRestoreId = ref<string | null>(null);
const confirmDeleteId = ref<string | null>(null);

const labelLength = computed(() => Array.from(labelInput.value.trim()).length);
const isOverLimit = computed(() => labelLength.value > MAX_LABEL_LENGTH);
const showCreateMetaRow = computed(
  () =>
    Boolean(validationError.value) ||
    isOverLimit.value ||
    labelLength.value >= COUNTER_SHOW_THRESHOLD
);

const manualCount = computed(() => props.snapshots.filter((s) => !s.isAuto).length);
const autoCount = computed(() => props.snapshots.filter((s) => s.isAuto).length);

const filteredSnapshots = computed(() => {
  if (props.compact) {
    return props.snapshots.slice(0, COMPACT_LIMIT);
  }
  if (activeFilter.value === "manual") {
    return props.snapshots.filter((s) => !s.isAuto);
  }
  if (activeFilter.value === "auto") {
    return props.snapshots.filter((s) => s.isAuto);
  }
  return props.snapshots;
});

const groupedSnapshots = computed<SnapshotGroup[]>(() => {
  const groups: SnapshotGroup[] = [];
  const byKey = new Map<string, SnapshotGroup>();

  for (const item of filteredSnapshots.value) {
    const { key, label } = formatDateGroup(item.createdAt);
    let group = byKey.get(key);
    if (!group) {
      group = { key, label, items: [] };
      byKey.set(key, group);
      groups.push(group);
    }
    group.items.push(item);
  }

  return groups;
});

const filterTabs = computed(() => [
  { id: "all" as const, label: t("snap.all"), count: props.snapshots.length },
  { id: "manual" as const, label: t("snap.manual"), count: manualCount.value },
  { id: "auto" as const, label: t("snap.auto"), count: autoCount.value },
]);

const isBusy = computed(
  () => props.creating || Boolean(props.restoringId) || Boolean(props.deletingId)
);

function handleKeydown(event: KeyboardEvent): void {
  if (event.key !== "Escape") return;
  if (confirmRestoreId.value) {
    confirmRestoreId.value = null;
    return;
  }
  if (confirmDeleteId.value) {
    confirmDeleteId.value = null;
  }
}

onMounted(() => {
  document.addEventListener("keydown", handleKeydown);
});

onBeforeUnmount(() => {
  document.removeEventListener("keydown", handleKeydown);
});

watch(
  () => [props.snapshots.length, autoCount.value] as const,
  ([len, autos]) => {
    if (len === 0 && activeFilter.value !== "all") {
      activeFilter.value = "all";
    } else if (autos === 0 && activeFilter.value === "auto") {
      activeFilter.value = "all";
    }
  }
);

watch(labelInput, () => {
  if (validationError.value && !isOverLimit.value) {
    validationError.value = null;
  }
});

function handleCreate(): void {
  if (!props.canEdit || isBusy.value) return;
  const trimmed = labelInput.value.trim();
  if (Array.from(trimmed).length > MAX_LABEL_LENGTH) {
    validationError.value = t("snap.tooLong");
    return;
  }
  validationError.value = null;
  emit("clear-error");
  emit("create", trimmed || null);
  labelInput.value = "";
}

function requestRestore(snapshot: SnapshotSummary): void {
  if (!props.canEdit || !snapshot.hasPayload || isBusy.value) return;
  confirmDeleteId.value = null;
  confirmRestoreId.value = snapshot.id;
}

function confirmRestore(snapshotId: string): void {
  if (!props.canEdit || isBusy.value) return;
  confirmRestoreId.value = null;
  emit("restore", snapshotId);
}

function requestDelete(snapshotId: string): void {
  if (!props.canEdit || isBusy.value) return;
  confirmRestoreId.value = null;
  confirmDeleteId.value = snapshotId;
}

function confirmDelete(snapshotId: string): void {
  if (!props.canEdit || isBusy.value) return;
  confirmDeleteId.value = null;
  emit("delete", snapshotId);
}

function formatDateGroup(iso: string): { key: string; label: string } {
  const date = new Date(iso);
  if (Number.isNaN(date.getTime())) {
    return { key: "other", label: t("snap.other") };
  }
  const pad = (n: number) => String(n).padStart(2, "0");
  const dateKey = `${date.getFullYear()}-${pad(date.getMonth() + 1)}-${pad(date.getDate())}`;

  const now = new Date();
  const todayKey = `${now.getFullYear()}-${pad(now.getMonth() + 1)}-${pad(now.getDate())}`;
  if (dateKey === todayKey) return { key: dateKey, label: t("snap.today") };

  const yesterday = new Date(now.getFullYear(), now.getMonth(), now.getDate() - 1);
  const yesterdayKey = `${yesterday.getFullYear()}-${pad(yesterday.getMonth() + 1)}-${pad(yesterday.getDate())}`;
  if (dateKey === yesterdayKey) return { key: dateKey, label: t("snap.yesterday") };

  return {
    key: dateKey,
    label: `${pad(date.getDate())}/${pad(date.getMonth() + 1)}/${date.getFullYear()}`,
  };
}

function formatRelativeTime(iso: string): string {
  const date = new Date(iso);
  if (Number.isNaN(date.getTime())) return iso;
  const diffSec = Math.floor((Date.now() - date.getTime()) / 1000);
  if (diffSec < 45) return t("snap.justNow");
  if (diffSec < 3600) return `${Math.floor(diffSec / 60)} ${t("snap.minsAgo")}`;
  const pad = (n: number) => String(n).padStart(2, "0");
  return `${pad(date.getHours())}:${pad(date.getMinutes())}`;
}

function formatFullTime(iso: string): string {
  const date = new Date(iso);
  if (Number.isNaN(date.getTime())) return iso;
  return date.toLocaleString(locale.value === "en" ? "en-US" : "vi-VN");
}

function snapshotDisplayTitle(snapshot: SnapshotSummary): string {
  const trimmed = snapshot.label?.trim();
  if (trimmed === "Trước khi khôi phục") return t("snap.beforeRestore");
  if (trimmed) return trimmed;
  return snapshot.isAuto ? t("snap.autoSaved") : t("snap.savedVersion");
}

function isBackupSnapshot(snapshot: SnapshotSummary): boolean {
  return snapshot.label?.trim() === "Trước khi khôi phục";
}

function snapshotDotClass(snapshot: SnapshotSummary): string {
  if (isBackupSnapshot(snapshot)) return "bg-[var(--warning)]";
  if (snapshot.isAuto) return "bg-[var(--border-strong)]";
  return "bg-[var(--accent-primary)]";
}
</script>

<template>
  <!-- Compact mode: embedded inside Properties when nothing is selected -->
  <div v-if="compact" class="space-y-2.5">
    <div class="flex items-center justify-between gap-2">
      <p class="text-[11px] font-semibold tracking-wider text-[var(--text-secondary)] uppercase">
        {{ t("snap.versions") }}
      </p>
      <span
        v-if="snapshots.length > 0"
        class="text-[11px] text-[var(--text-secondary)] tabular-nums"
      >
        {{ snapshots.length }} {{ t("snap.countUnit") }}
      </span>
    </div>

    <div
      v-if="!canEdit && (readOnlyReason === 'kicked' || readOnlyReason === 'conflict')"
      :role="readOnlyNotice.role"
      class="flex items-start gap-2 rounded-lg border px-2.5 py-2"
      :class="readOnlyNotice.cardClass"
    >
      <component
        :is="readOnlyNotice.icon"
        class="mt-[1px] h-3.5 w-3.5 shrink-0"
        :stroke-width="1.8"
        :class="readOnlyNotice.iconClass"
        aria-hidden="true"
      />
      <div class="min-w-0">
        <p class="text-[12px] font-medium leading-tight" :class="readOnlyNotice.titleClass">
          {{ readOnlyNotice.title }}
        </p>
        <p class="mt-0.5 text-[11px] leading-[1.4]" :class="readOnlyNotice.descClass">
          {{ readOnlyNotice.description }}
        </p>
      </div>
    </div>

    <form v-else-if="canEdit" class="space-y-1.5" @submit.prevent="handleCreate">
      <div
        class="flex h-8 items-center gap-1 rounded-lg border bg-[var(--bg-surface)] pl-2.5 pr-1 transition focus-within:bg-[var(--bg-app)] focus-within:ring-2"
        :class="
          validationError || isOverLimit
            ? 'border-[var(--danger)] focus-within:ring-[var(--danger)]/20'
            : 'border-[var(--border-default)] focus-within:border-[var(--border-strong)] focus-within:ring-[var(--text-primary)]/10'
        "
      >
        <input
          v-model="labelInput"
          type="text"
          :placeholder="t('snap.placeholder')"
          :aria-label="t('snap.placeholder')"
          :aria-invalid="Boolean(validationError || isOverLimit)"
          class="min-w-0 flex-1 bg-transparent text-[12px] text-[var(--text-primary)] placeholder:text-[var(--text-secondary)]/70 outline-none"
          :disabled="isBusy"
        />
        <button
          type="submit"
          class="inline-flex h-6 shrink-0 cursor-pointer items-center gap-1 rounded-md bg-[var(--primary)] px-2 text-[11px] font-medium text-[var(--primary-fg)] transition hover:opacity-90 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--accent-primary)] disabled:cursor-not-allowed disabled:opacity-50"
          :disabled="isBusy"
        >
          <Loader2 v-if="creating" class="h-3 w-3 animate-spin" aria-hidden="true" />
          <Plus v-else class="h-3 w-3 stroke-[2.2]" aria-hidden="true" />
          <span>{{ t("snap.save") }}</span>
        </button>
      </div>

      <div
        v-if="showCreateMetaRow"
        class="flex items-center justify-between gap-2 px-0.5 text-[10.5px]"
      >
        <span
          v-if="validationError || isOverLimit"
          class="font-medium text-[var(--danger-text)]"
          role="alert"
        >
          {{ validationError || t("snap.tooLong") }}
        </span>
        <span v-else class="text-[var(--text-secondary)]">{{ t("snap.maxChars") }}</span>
        <span
          class="shrink-0 tabular-nums"
          :class="
            isOverLimit ? 'font-semibold text-[var(--danger-text)]' : 'text-[var(--text-secondary)]'
          "
        >
          {{ labelLength }}/{{ MAX_LABEL_LENGTH }}
        </span>
      </div>
    </form>

    <div
      v-if="error"
      class="flex items-start gap-1.5 rounded-md border border-[var(--danger)]/25 bg-[var(--danger-soft)] px-2.5 py-1.5 text-[11px] text-[var(--danger-text)]"
      role="alert"
    >
      <AlertTriangle class="mt-0.5 h-3 w-3 shrink-0" aria-hidden="true" />
      <span class="flex-1">{{ error }}</span>
      <button
        type="button"
        :aria-label="t('snap.closeError')"
        class="cursor-pointer rounded p-0.5 hover:bg-black/10"
        @click="emit('clear-error')"
      >
        <X class="h-3 w-3" />
      </button>
    </div>

    <!-- Loading skeleton -->
    <div v-if="loading && snapshots.length === 0" class="space-y-2 py-1" aria-busy="true">
      <div v-for="n in 2" :key="n" class="flex items-center gap-2">
        <div class="h-2 w-2 shrink-0 animate-pulse rounded-full bg-[var(--border-default)]" />
        <div class="h-3 flex-1 animate-pulse rounded bg-[var(--bg-canvas)]" />
      </div>
    </div>

    <!-- Quiet single-line empty state -->
    <p
      v-else-if="snapshots.length === 0"
      class="flex items-center gap-1.5 text-[11.5px] leading-snug text-[var(--text-secondary)]"
    >
      <span
        class="h-1.5 w-1.5 shrink-0 rounded-full"
        :class="canEdit ? 'bg-[var(--success)]' : 'bg-[var(--border-strong)]'"
        aria-hidden="true"
      />
      {{ canEdit ? t("snap.emptyCompact") : t("snap.empty") }}
    </p>

    <!-- Recent items list -->
    <div v-else class="space-y-1">
      <ol class="space-y-0.5">
        <li
          v-for="item in filteredSnapshots"
          :key="item.id"
          class="group relative pl-4 before:absolute before:left-[4px] before:top-[15px] before:-bottom-[17px] before:w-px before:bg-[var(--border-default)] last:before:hidden"
        >
          <span
            class="absolute left-[0.5px] top-[11px] z-[1] h-[8px] w-[8px] rounded-full ring-2 ring-[var(--bg-app)]"
            :class="snapshotDotClass(item)"
            aria-hidden="true"
          />

          <div
            class="rounded-md px-1.5 py-1.5 transition"
            :class="
              confirmRestoreId === item.id || confirmDeleteId === item.id
                ? 'bg-[var(--bg-surface)]'
                : 'hover:bg-[var(--bg-surface)]'
            "
          >
            <div class="flex items-start justify-between gap-1.5">
              <div class="min-w-0 flex-1">
                <p
                  class="truncate text-[12px] leading-snug"
                  :class="
                    item.isAuto && !item.label?.trim()
                      ? 'font-normal text-[var(--text-secondary)]'
                      : 'font-medium text-[var(--text-primary)]'
                  "
                >
                  {{ snapshotDisplayTitle(item) }}
                </p>
                <div
                  class="mt-0.5 flex items-center gap-1 text-[10.5px] text-[var(--text-secondary)] tabular-nums"
                >
                  <span :title="formatFullTime(item.createdAt)">
                    {{ formatRelativeTime(item.createdAt) }}
                  </span>
                  <span aria-hidden="true">·</span>
                  <span>{{
                    item.hasPayload ? `${item.nodeCount} ${t("snap.blocksUnit")}` : t("snap.empty")
                  }}</span>
                </div>
              </div>

              <div
                v-if="confirmRestoreId !== item.id && confirmDeleteId !== item.id"
                class="flex shrink-0 items-center gap-0.5"
              >
                <button
                  type="button"
                  :aria-label="`${t('snap.restoreBtn')} ${snapshotDisplayTitle(item)}`"
                  :title="
                    !item.hasPayload
                      ? t('snap.noLocalData')
                      : !canEdit
                        ? t('snap.viewOnlyTip')
                        : t('snap.restoreTip')
                  "
                  class="inline-flex h-6 w-6 cursor-pointer items-center justify-center rounded text-[var(--text-secondary)] transition hover:bg-[var(--bg-canvas)] hover:text-[var(--text-primary)] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--text-primary)] disabled:cursor-not-allowed disabled:opacity-40"
                  :disabled="!canEdit || !item.hasPayload || isBusy"
                  @click="requestRestore(item)"
                >
                  <Loader2 v-if="restoringId === item.id" class="h-3 w-3 animate-spin" />
                  <RotateCcw v-else class="h-3 w-3" />
                </button>
                <button
                  type="button"
                  :aria-label="t('snap.deleteTip')"
                  :title="t('snap.deleteTip')"
                  class="inline-flex h-6 w-6 cursor-pointer items-center justify-center rounded text-[var(--text-secondary)]/75 transition hover:bg-[var(--danger-soft)] hover:text-[var(--danger-text)] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--danger)] disabled:cursor-not-allowed disabled:opacity-40"
                  :disabled="!canEdit || isBusy"
                  @click="requestDelete(item.id)"
                >
                  <Trash2 class="h-3 w-3" />
                </button>
              </div>
            </div>

            <!-- Inline confirm restore -->
            <div
              v-if="confirmRestoreId === item.id"
              class="mt-1.5 rounded bg-[var(--warning-soft)] px-2 py-1.5 text-[11px]"
            >
              <p class="leading-snug text-[var(--warning-text)]">
                {{
                  isShared ? t("snap.restoreConfirmShared") : t("snap.restoreConfirmLocalCompact")
                }}
              </p>
              <div class="mt-1.5 flex items-center justify-end gap-1">
                <button
                  type="button"
                  class="cursor-pointer rounded px-1.5 py-0.5 text-[10.5px] font-medium text-[var(--text-secondary)] hover:bg-black/5 hover:text-[var(--text-primary)]"
                  @click="confirmRestoreId = null"
                >
                  {{ t("snap.cancel") }}
                </button>
                <button
                  type="button"
                  class="inline-flex cursor-pointer items-center gap-1 rounded bg-[var(--warning-solid)] px-2 py-0.5 text-[10.5px] font-medium text-[var(--warning-fg)] hover:opacity-90 disabled:opacity-50"
                  :disabled="isBusy"
                  @click="confirmRestore(item.id)"
                >
                  <Loader2 v-if="restoringId === item.id" class="h-2.5 w-2.5 animate-spin" />
                  <span>{{ t("snap.restoreBtn") }}</span>
                </button>
              </div>
            </div>

            <!-- Inline confirm delete -->
            <div
              v-else-if="confirmDeleteId === item.id"
              class="mt-1.5 flex items-center justify-between gap-1.5 rounded bg-[var(--danger-soft)] px-2 py-1 text-[11px]"
            >
              <span class="font-medium text-[var(--danger-text)]">{{
                t("snap.deleteConfirm")
              }}</span>
              <div class="flex items-center gap-1">
                <button
                  type="button"
                  class="cursor-pointer rounded px-1.5 py-0.5 text-[10.5px] font-medium text-[var(--text-secondary)] hover:bg-black/5 hover:text-[var(--text-primary)]"
                  @click="confirmDeleteId = null"
                >
                  {{ t("snap.cancel") }}
                </button>
                <button
                  type="button"
                  class="inline-flex cursor-pointer items-center gap-1 rounded bg-[var(--danger-solid)] px-2 py-0.5 text-[10.5px] font-medium text-white hover:opacity-90 disabled:opacity-50"
                  :disabled="isBusy"
                  @click="confirmDelete(item.id)"
                >
                  <Loader2 v-if="deletingId === item.id" class="h-2.5 w-2.5 animate-spin" />
                  <span>{{ t("snap.deleteBtn") }}</span>
                </button>
              </div>
            </div>
          </div>
        </li>
      </ol>

      <button
        v-if="snapshots.length > COMPACT_LIMIT"
        type="button"
        class="mt-1 flex w-full cursor-pointer items-center justify-center gap-1 rounded-md py-1.5 text-[11.5px] font-medium text-[var(--text-secondary)] transition hover:bg-[var(--bg-surface)] hover:text-[var(--text-primary)]"
        @click="emit('view-all')"
      >
        <span>{{ t("snap.viewAllPrefix") }} {{ snapshots.length }} {{ t("snap.countUnit") }}</span>
        <ChevronRight class="h-3.5 w-3.5" aria-hidden="true" />
      </button>
    </div>
  </div>

  <!-- Full mode: docked History tab inside RightSidebar (no backdrop!) -->
  <div v-else class="flex h-full min-h-0 flex-col">
    <!-- Controls -->
    <div
      class="shrink-0 border-b border-[var(--border-default)] px-3.5 pt-3"
      :class="snapshots.length > 0 && autoCount > 0 ? 'pb-0' : 'pb-3'"
    >
      <div class="mb-2.5 flex items-center justify-between gap-2">
        <p class="text-[11px] font-semibold tracking-wider text-[var(--text-secondary)] uppercase">
          {{ t("snap.historyTitle") }}
        </p>
        <span
          v-if="snapshots.length > 0"
          class="shrink-0 text-[11px] text-[var(--text-secondary)] tabular-nums"
        >
          {{ snapshots.length }} {{ t("snap.countUnit") }}
        </span>
      </div>

      <div
        v-if="!canEdit && (readOnlyReason === 'kicked' || readOnlyReason === 'conflict')"
        :role="readOnlyNotice.role"
        class="flex items-start gap-2 rounded-lg border px-2.5 py-2"
        :class="readOnlyNotice.cardClass"
      >
        <component
          :is="readOnlyNotice.icon"
          class="mt-[1px] h-3.5 w-3.5 shrink-0"
          :stroke-width="1.8"
          :class="readOnlyNotice.iconClass"
          aria-hidden="true"
        />
        <div class="min-w-0">
          <p class="text-[12px] font-medium leading-tight" :class="readOnlyNotice.titleClass">
            {{ readOnlyNotice.title }}
          </p>
          <p class="mt-0.5 text-[11px] leading-[1.4]" :class="readOnlyNotice.descClass">
            {{ readOnlyNotice.description }}
          </p>
        </div>
      </div>

      <form v-else-if="canEdit" class="space-y-1.5" @submit.prevent="handleCreate">
        <div
          class="flex h-9 items-center gap-1 rounded-lg border bg-[var(--bg-surface)] pl-3 pr-1 transition focus-within:bg-[var(--bg-app)] focus-within:ring-2"
          :class="
            validationError || isOverLimit
              ? 'border-[var(--danger)] focus-within:ring-[var(--danger)]/20'
              : 'border-[var(--border-default)] focus-within:border-[var(--border-strong)] focus-within:ring-[var(--text-primary)]/10'
          "
        >
          <input
            v-model="labelInput"
            type="text"
            :placeholder="t('snap.placeholderFull')"
            :aria-label="t('snap.placeholderFull')"
            :aria-invalid="Boolean(validationError || isOverLimit)"
            class="min-w-0 flex-1 bg-transparent text-[12px] text-[var(--text-primary)] placeholder:text-[var(--text-secondary)]/70 outline-none"
            :disabled="isBusy"
          />
          <button
            type="submit"
            class="inline-flex h-7 shrink-0 cursor-pointer items-center gap-1 rounded-md bg-[var(--primary)] px-2.5 text-[11.5px] font-medium text-[var(--primary-fg)] transition hover:opacity-90 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--accent-primary)] disabled:cursor-not-allowed disabled:opacity-50"
            :disabled="isBusy"
          >
            <Loader2 v-if="creating" class="h-3 w-3 animate-spin" aria-hidden="true" />
            <Plus v-else class="h-3 w-3 stroke-[2.2]" aria-hidden="true" />
            <span>{{ t("snap.saveMilestone") }}</span>
          </button>
        </div>

        <div
          v-if="showCreateMetaRow"
          class="flex items-center justify-between gap-2 px-0.5 text-[10.5px]"
        >
          <span
            v-if="validationError || isOverLimit"
            class="font-medium text-[var(--danger-text)]"
            role="alert"
          >
            {{ validationError || t("snap.tooLong") }}
          </span>
          <span v-else class="text-[var(--text-secondary)]">{{ t("snap.maxChars") }}</span>
          <span
            class="shrink-0 tabular-nums"
            :class="
              isOverLimit
                ? 'font-semibold text-[var(--danger-text)]'
                : 'text-[var(--text-secondary)]'
            "
          >
            {{ labelLength }}/{{ MAX_LABEL_LENGTH }}
          </span>
        </div>
      </form>

      <!-- Underline filter tabs (shown only when auto/backup snapshots exist alongside manual ones) -->
      <div
        v-if="snapshots.length > 0 && autoCount > 0"
        class="mt-1.5 flex items-center gap-4"
        role="tablist"
        :aria-label="t('snap.filterAria')"
      >
        <button
          v-for="tab in filterTabs"
          :key="tab.id"
          type="button"
          role="tab"
          :aria-selected="activeFilter === tab.id"
          class="relative -mb-px inline-flex cursor-pointer items-center gap-1 border-b-2 py-2 text-[11.5px] transition focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-inset focus-visible:ring-[var(--accent-primary)]"
          :class="
            activeFilter === tab.id
              ? 'border-[var(--text-primary)] font-semibold text-[var(--text-primary)]'
              : 'border-transparent font-medium text-[var(--text-secondary)] hover:text-[var(--text-primary)]'
          "
          @click="activeFilter = tab.id"
        >
          <span>{{ tab.label }}</span>
          <span
            class="text-[10.5px] tabular-nums"
            :class="
              activeFilter === tab.id
                ? 'font-normal text-[var(--text-secondary)]'
                : 'font-normal opacity-65'
            "
          >
            {{ tab.count }}
          </span>
        </button>
      </div>
    </div>

    <!-- Body -->
    <div class="min-h-0 flex-1 overflow-y-auto overscroll-contain px-3 py-3">
      <div
        v-if="error"
        class="mb-3 flex items-start gap-2 rounded-md border border-[var(--danger)]/25 bg-[var(--danger-soft)] px-2.5 py-2 text-[11.5px] text-[var(--danger-text)]"
        role="alert"
      >
        <AlertTriangle class="mt-0.5 h-3.5 w-3.5 shrink-0" aria-hidden="true" />
        <span class="flex-1">{{ error }}</span>
        <button
          type="button"
          :aria-label="t('snap.closeError')"
          class="cursor-pointer rounded p-0.5 hover:bg-black/10"
          @click="emit('clear-error')"
        >
          <X class="h-3 w-3" />
        </button>
      </div>

      <!-- Loading skeleton -->
      <div v-if="loading && snapshots.length === 0" class="space-y-3 px-0.5" aria-busy="true">
        <div v-for="n in 4" :key="n" class="flex items-start gap-2.5">
          <div
            class="mt-1 h-2 w-2 shrink-0 animate-pulse rounded-full bg-[var(--border-default)]"
          />
          <div class="flex-1 space-y-1.5">
            <div class="h-3 w-2/3 animate-pulse rounded bg-[var(--bg-canvas)]" />
            <div class="h-2.5 w-1/3 animate-pulse rounded bg-[var(--bg-canvas)]" />
          </div>
        </div>
      </div>

      <!-- Empty state -->
      <div
        v-else-if="filteredSnapshots.length === 0"
        class="flex flex-col items-center justify-center px-3 py-10 text-center"
      >
        <Clock class="h-5 w-5 text-[var(--text-secondary)]/50" aria-hidden="true" />
        <p class="mt-2.5 text-[12.5px] font-medium text-[var(--text-primary)]">
          {{ snapshots.length === 0 ? t("snap.emptyTitle") : t("snap.emptyFilterTitle") }}
        </p>
        <p class="mt-1 max-w-[210px] text-[11.5px] leading-relaxed text-[var(--text-secondary)]">
          {{ snapshots.length === 0 ? t("snap.emptyDesc") : t("snap.emptyFilterDesc") }}
        </p>
        <button
          v-if="snapshots.length > 0 && activeFilter !== 'all'"
          type="button"
          class="mt-2.5 cursor-pointer text-[11.5px] font-medium text-[var(--accent-text)] hover:underline"
          @click="activeFilter = 'all'"
        >
          {{ t("snap.viewAllShort") }}
        </button>
      </div>

      <!-- Date-grouped clean timeline -->
      <div v-else class="space-y-4">
        <section v-for="group in groupedSnapshots" :key="group.key">
          <h3
            class="mb-1.5 px-0.5 text-[10.5px] font-semibold tracking-wider text-[var(--text-secondary)] uppercase"
          >
            {{ group.label }}
          </h3>

          <ol class="space-y-0.5">
            <li
              v-for="item in group.items"
              :key="item.id"
              class="group relative pl-4 before:absolute before:left-[4px] before:top-[15px] before:-bottom-[17px] before:w-px before:bg-[var(--border-default)] last:before:hidden"
            >
              <span
                class="absolute left-[0.5px] top-[11px] z-[1] h-[8px] w-[8px] rounded-full ring-2 ring-[var(--bg-app)]"
                :class="snapshotDotClass(item)"
                aria-hidden="true"
              />

              <div
                class="rounded-md px-1.5 py-1.5 transition"
                :class="
                  confirmRestoreId === item.id || confirmDeleteId === item.id
                    ? 'bg-[var(--bg-surface)]'
                    : 'hover:bg-[var(--bg-surface)]'
                "
              >
                <div class="flex items-start justify-between gap-1.5">
                  <div class="min-w-0 flex-1">
                    <p
                      class="truncate text-[12px] leading-snug"
                      :class="
                        item.isAuto && !item.label?.trim()
                          ? 'font-normal text-[var(--text-secondary)]'
                          : 'font-medium text-[var(--text-primary)]'
                      "
                    >
                      {{ snapshotDisplayTitle(item) }}
                    </p>

                    <div
                      class="mt-0.5 flex items-center gap-1 text-[10.5px] text-[var(--text-secondary)] tabular-nums"
                    >
                      <span :title="formatFullTime(item.createdAt)">
                        {{ formatRelativeTime(item.createdAt) }}
                      </span>
                      <span aria-hidden="true">·</span>
                      <span>
                        {{
                          item.hasPayload
                            ? `${item.nodeCount} ${t("snap.blocksUnit")}`
                            : t("snap.noData")
                        }}
                      </span>
                    </div>
                  </div>

                  <div
                    v-if="confirmRestoreId !== item.id && confirmDeleteId !== item.id"
                    class="flex shrink-0 items-center gap-0.5"
                  >
                    <button
                      type="button"
                      :aria-label="`${t('snap.restoreBtn')} ${snapshotDisplayTitle(item)}`"
                      :title="
                        !item.hasPayload
                          ? t('snap.noLocalData')
                          : !canEdit
                            ? t('snap.viewOnlyTip')
                            : t('snap.restoreTip')
                      "
                      class="inline-flex h-6 w-6 cursor-pointer items-center justify-center rounded text-[var(--text-secondary)] transition hover:bg-[var(--bg-canvas)] hover:text-[var(--text-primary)] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--text-primary)] disabled:cursor-not-allowed disabled:opacity-40"
                      :disabled="!canEdit || !item.hasPayload || isBusy"
                      @click="requestRestore(item)"
                    >
                      <Loader2 v-if="restoringId === item.id" class="h-3 w-3 animate-spin" />
                      <RotateCcw v-else class="h-3 w-3" />
                    </button>

                    <button
                      type="button"
                      :aria-label="t('snap.deleteTip')"
                      :title="t('snap.deleteTip')"
                      class="inline-flex h-6 w-6 cursor-pointer items-center justify-center rounded text-[var(--text-secondary)]/75 transition hover:bg-[var(--danger-soft)] hover:text-[var(--danger-text)] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--danger)] disabled:cursor-not-allowed disabled:opacity-40"
                      :disabled="!canEdit || isBusy"
                      @click="requestDelete(item.id)"
                    >
                      <Trash2 class="h-3 w-3" />
                    </button>
                  </div>
                </div>

                <!-- Inline confirm restore -->
                <div
                  v-if="confirmRestoreId === item.id"
                  class="mt-1.5 rounded bg-[var(--warning-soft)] px-2 py-1.5 text-[11px]"
                >
                  <p class="leading-snug text-[var(--warning-text)]">
                    {{
                      isShared ? t("snap.restoreConfirmShared") : t("snap.restoreConfirmLocalFull")
                    }}
                  </p>
                  <div class="mt-1.5 flex items-center justify-end gap-1">
                    <button
                      type="button"
                      class="cursor-pointer rounded px-1.5 py-0.5 text-[10.5px] font-medium text-[var(--text-secondary)] hover:bg-black/5 hover:text-[var(--text-primary)]"
                      @click="confirmRestoreId = null"
                    >
                      {{ t("snap.cancel") }}
                    </button>
                    <button
                      type="button"
                      class="inline-flex cursor-pointer items-center gap-1 rounded bg-[var(--warning-solid)] px-2 py-0.5 text-[10.5px] font-medium text-[var(--warning-fg)] hover:opacity-90 disabled:opacity-50"
                      :disabled="isBusy"
                      @click="confirmRestore(item.id)"
                    >
                      <Loader2 v-if="restoringId === item.id" class="h-2.5 w-2.5 animate-spin" />
                      <span>{{ t("snap.restoreBtn") }}</span>
                    </button>
                  </div>
                </div>

                <!-- Inline confirm delete -->
                <div
                  v-else-if="confirmDeleteId === item.id"
                  class="mt-1.5 flex items-center justify-between gap-1.5 rounded bg-[var(--danger-soft)] px-2 py-1 text-[11px]"
                >
                  <span class="font-medium text-[var(--danger-text)]">{{
                    t("snap.deleteConfirmFull")
                  }}</span>
                  <div class="flex items-center gap-1">
                    <button
                      type="button"
                      class="cursor-pointer rounded px-1.5 py-0.5 text-[10.5px] font-medium text-[var(--text-secondary)] hover:bg-black/5 hover:text-[var(--text-primary)]"
                      @click="confirmDeleteId = null"
                    >
                      {{ t("snap.cancel") }}
                    </button>
                    <button
                      type="button"
                      class="inline-flex cursor-pointer items-center gap-1 rounded bg-[var(--danger-solid)] px-2 py-0.5 text-[10.5px] font-medium text-white hover:opacity-90 disabled:opacity-50"
                      :disabled="isBusy"
                      @click="confirmDelete(item.id)"
                    >
                      <Loader2 v-if="deletingId === item.id" class="h-2.5 w-2.5 animate-spin" />
                      <span>{{ t("snap.deleteBtn") }}</span>
                    </button>
                  </div>
                </div>
              </div>
            </li>
          </ol>
        </section>
      </div>
    </div>
  </div>
</template>
