<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, ref, watch } from "vue";
import {
  AlertTriangle,
  Clock,
  History,
  Layers,
  Loader2,
  Plus,
  RotateCcw,
  Trash2,
  X,
} from "lucide-vue-next";
import type { SnapshotSummary } from "../../adapters/backendAdapter";

type FilterTab = "all" | "manual" | "auto";

const MAX_LABEL_LENGTH = 60;
const LABEL_TOO_LONG_MSG = "Tên bản snapshot không được vượt quá 60 ký tự.";

const props = withDefaults(
  defineProps<{
    open: boolean;
    snapshots: readonly SnapshotSummary[];
    canEdit: boolean;
    isShared?: boolean;
    loading?: boolean;
    creating?: boolean;
    restoringId?: string | null;
    deletingId?: string | null;
    error?: string | null;
  }>(),
  {
    isShared: false,
    loading: false,
    creating: false,
    restoringId: null,
    deletingId: null,
    error: null,
  }
);

const emit = defineEmits<{
  (e: "close"): void;
  (e: "create", label: string | null): void;
  (e: "restore", snapshotId: string): void;
  (e: "delete", snapshotId: string): void;
  (e: "clear-error"): void;
}>();

const labelInput = ref("");
const labelInputRef = ref<HTMLInputElement | null>(null);
const validationError = ref<string | null>(null);
const activeFilter = ref<FilterTab>("all");
const confirmRestoreId = ref<string | null>(null);
const confirmDeleteId = ref<string | null>(null);

const labelLength = computed(() => Array.from(labelInput.value.trim()).length);
const isOverLimit = computed(() => labelLength.value > MAX_LABEL_LENGTH);

const filteredSnapshots = computed(() => {
  if (activeFilter.value === "manual") {
    return props.snapshots.filter((s) => !s.isAuto);
  }
  if (activeFilter.value === "auto") {
    return props.snapshots.filter((s) => s.isAuto);
  }
  return props.snapshots;
});

const manualCount = computed(() => props.snapshots.filter((s) => !s.isAuto).length);
const autoCount = computed(() => props.snapshots.filter((s) => s.isAuto).length);

const isBusy = computed(
  () => props.creating || Boolean(props.restoringId) || Boolean(props.deletingId)
);

function handleKeydown(event: KeyboardEvent): void {
  if (!props.open) return;
  if (event.key === "Escape") {
    if (confirmRestoreId.value) {
      confirmRestoreId.value = null;
      return;
    }
    if (confirmDeleteId.value) {
      confirmDeleteId.value = null;
      return;
    }
    emit("close");
  }
}

watch(
  () => props.open,
  async (open) => {
    if (open) {
      confirmRestoreId.value = null;
      confirmDeleteId.value = null;
      validationError.value = null;
      document.addEventListener("keydown", handleKeydown);
      await nextTick();
      labelInputRef.value?.focus();
    } else {
      document.removeEventListener("keydown", handleKeydown);
    }
  }
);

watch(labelInput, () => {
  if (validationError.value && !isOverLimit.value) {
    validationError.value = null;
  }
});

onBeforeUnmount(() => {
  document.removeEventListener("keydown", handleKeydown);
});

function handleCreate(): void {
  if (!props.canEdit || isBusy.value) return;
  const trimmed = labelInput.value.trim();
  if (Array.from(trimmed).length > MAX_LABEL_LENGTH) {
    validationError.value = LABEL_TOO_LONG_MSG;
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

function formatRelativeTime(iso: string): string {
  const date = new Date(iso);
  if (Number.isNaN(date.getTime())) return iso;
  const diffSec = Math.floor((Date.now() - date.getTime()) / 1000);
  if (diffSec < 45) return "Vừa xong";
  if (diffSec < 3600) return `${Math.floor(diffSec / 60)} phút trước`;
  if (diffSec < 86400) return `${Math.floor(diffSec / 3600)} giờ trước`;
  const pad = (n: number) => String(n).padStart(2, "0");
  return `${pad(date.getDate())}/${pad(date.getMonth() + 1)}/${date.getFullYear()} ${pad(date.getHours())}:${pad(date.getMinutes())}`;
}

function formatFullTime(iso: string): string {
  const date = new Date(iso);
  if (Number.isNaN(date.getTime())) return iso;
  return date.toLocaleString("vi-VN");
}

function snapshotDisplayTitle(snapshot: SnapshotSummary): string {
  return snapshot.label?.trim() || "Tự động lưu";
}
</script>

<template>
  <Teleport to="body">
    <Transition
      enter-active-class="transition duration-200 ease-out"
      enter-from-class="opacity-0"
      enter-to-class="opacity-100"
      leave-active-class="transition duration-150 ease-in"
      leave-from-class="opacity-100"
      leave-to-class="opacity-0"
    >
      <div
        v-if="open"
        class="fixed inset-0 z-50 flex justify-end bg-black/25 backdrop-blur-[1px]"
        @click.self="emit('close')"
      >
        <aside
          role="dialog"
          aria-modal="true"
          aria-labelledby="snapshots-drawer-title"
          class="flex h-full w-full max-w-[392px] flex-col border-l border-[var(--border-default)] bg-[var(--bg-elevated)] text-[var(--text-primary)] shadow-[-16px_0_48px_-16px_rgba(9,9,11,0.22)]"
        >
          <!-- Header -->
          <header
            class="flex shrink-0 items-center justify-between gap-3 border-b border-[var(--border-default)] px-5 py-4"
          >
            <div class="flex min-w-0 items-center gap-2.5">
              <span
                class="flex h-8 w-8 shrink-0 items-center justify-center rounded-lg border border-[var(--accent-primary)]/25 bg-[var(--accent-soft)] text-[var(--accent-primary)]"
              >
                <History class="h-4 w-4" aria-hidden="true" />
              </span>
              <div class="min-w-0">
                <div class="flex items-center gap-2">
                  <h2
                    id="snapshots-drawer-title"
                    class="truncate text-[14.5px] font-bold tracking-[-0.01em]"
                  >
                    Lịch sử phiên bản
                  </h2>
                  <span
                    class="shrink-0 rounded-full border border-[var(--border-default)] bg-[var(--bg-surface)] px-2 py-0.5 text-[10.5px] font-semibold text-[var(--text-secondary)]"
                  >
                    {{ snapshots.length }} mốc
                  </span>
                </div>
                <p
                  class="mt-0.5 flex items-center gap-1.5 text-[11px] text-[var(--text-secondary)]"
                >
                  <span class="h-1.5 w-1.5 rounded-full bg-[var(--success)]" aria-hidden="true" />
                  Tự động lưu sau 5 giây ngừng thao tác
                </p>
              </div>
            </div>

            <button
              type="button"
              aria-label="Đóng lịch sử phiên bản"
              class="inline-flex h-8 w-8 shrink-0 cursor-pointer items-center justify-center rounded-lg text-[var(--text-secondary)] transition hover:bg-[var(--bg-surface)] hover:text-[var(--text-primary)] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--accent-primary)]"
              @click="emit('close')"
            >
              <X class="h-4 w-4" />
            </button>
          </header>

          <!-- Create snapshot form -->
          <div
            class="shrink-0 border-b border-[var(--border-default)] bg-[var(--bg-surface)]/65 px-5 py-3.5"
          >
            <div
              v-if="!canEdit"
              class="rounded-lg border border-[var(--warning)]/30 bg-[var(--warning-soft)] px-3 py-2 text-[11.5px] text-[var(--warning)]"
            >
              Bạn đang ở quyền <strong>Chỉ xem</strong> nên không thể tạo, khôi phục hoặc xóa mốc.
            </div>

            <form v-else class="space-y-2" @submit.prevent="handleCreate">
              <div class="flex items-center gap-2">
                <input
                  ref="labelInputRef"
                  v-model="labelInput"
                  type="text"
                  placeholder="Tên mốc (VD: Trước khi sửa header)"
                  aria-label="Tên bản snapshot"
                  :aria-invalid="Boolean(validationError || isOverLimit)"
                  class="min-w-0 flex-1 rounded-lg border bg-[var(--bg-elevated)] px-3 py-2 text-[12.5px] text-[var(--text-primary)] placeholder:text-[var(--text-secondary)]/70 outline-none transition focus:ring-2"
                  :class="
                    validationError || isOverLimit
                      ? 'border-[var(--danger)] focus:ring-[var(--danger)]/30'
                      : 'border-[var(--border-default)] focus:border-[var(--accent-primary)] focus:ring-[var(--accent-primary)]/20'
                  "
                  :disabled="isBusy"
                />
                <button
                  type="submit"
                  class="inline-flex h-[36px] shrink-0 cursor-pointer items-center gap-1.5 rounded-lg bg-[var(--primary)] px-3 text-[12px] font-semibold text-[var(--primary-fg)] transition hover:opacity-90 disabled:cursor-not-allowed disabled:opacity-50"
                  :disabled="isBusy"
                >
                  <Loader2 v-if="creating" class="h-3.5 w-3.5 animate-spin" />
                  <Plus v-else class="h-3.5 w-3.5" />
                  <span>Lưu mốc</span>
                </button>
              </div>

              <div class="flex items-center justify-between gap-2 text-[11px]">
                <span
                  v-if="validationError || isOverLimit"
                  class="font-medium text-[var(--danger)]"
                  role="alert"
                >
                  {{ validationError || LABEL_TOO_LONG_MSG }}
                </span>
                <span v-else class="text-[var(--text-secondary)]">
                  Bỏ trống để lưu nhanh theo thời gian.
                </span>
                <span
                  class="shrink-0 font-mono tabular-nums"
                  :class="
                    isOverLimit
                      ? 'font-semibold text-[var(--danger)]'
                      : 'text-[var(--text-secondary)]'
                  "
                >
                  {{ labelLength }}/{{ MAX_LABEL_LENGTH }}
                </span>
              </div>
            </form>

            <!-- Filter segmented control -->
            <div
              class="mt-3 grid grid-cols-3 gap-1 rounded-lg border border-[var(--border-default)] bg-[var(--bg-elevated)] p-0.5 text-[11.5px]"
              role="tablist"
              aria-label="Lọc loại snapshot"
            >
              <button
                type="button"
                role="tab"
                :aria-selected="activeFilter === 'all'"
                class="cursor-pointer rounded-md px-2 py-1 font-medium transition"
                :class="
                  activeFilter === 'all'
                    ? 'bg-[var(--primary)] text-[var(--primary-fg)]'
                    : 'text-[var(--text-secondary)] hover:text-[var(--text-primary)]'
                "
                @click="activeFilter = 'all'"
              >
                Tất cả ({{ snapshots.length }})
              </button>
              <button
                type="button"
                role="tab"
                :aria-selected="activeFilter === 'manual'"
                class="cursor-pointer rounded-md px-2 py-1 font-medium transition"
                :class="
                  activeFilter === 'manual'
                    ? 'bg-[var(--primary)] text-[var(--primary-fg)]'
                    : 'text-[var(--text-secondary)] hover:text-[var(--text-primary)]'
                "
                @click="activeFilter = 'manual'"
              >
                Thủ công ({{ manualCount }})
              </button>
              <button
                type="button"
                role="tab"
                :aria-selected="activeFilter === 'auto'"
                class="cursor-pointer rounded-md px-2 py-1 font-medium transition"
                :class="
                  activeFilter === 'auto'
                    ? 'bg-[var(--primary)] text-[var(--primary-fg)]'
                    : 'text-[var(--text-secondary)] hover:text-[var(--text-primary)]'
                "
                @click="activeFilter = 'auto'"
              >
                Tự động ({{ autoCount }})
              </button>
            </div>
          </div>

          <!-- Body -->
          <div class="flex-1 overflow-y-auto px-5 py-4">
            <div
              v-if="error"
              class="mb-3 flex items-start gap-2 rounded-xl border border-[var(--danger)]/30 bg-[var(--danger-soft)] px-3 py-2.5 text-[12px] text-[var(--danger)]"
              role="alert"
            >
              <AlertTriangle class="mt-0.5 h-3.5 w-3.5 shrink-0" aria-hidden="true" />
              <span class="flex-1">{{ error }}</span>
              <button
                type="button"
                aria-label="Đóng lỗi"
                class="cursor-pointer rounded p-0.5 hover:bg-black/10"
                @click="emit('clear-error')"
              >
                <X class="h-3 w-3" />
              </button>
            </div>

            <!-- Loading skeleton -->
            <div v-if="loading" class="space-y-3" aria-busy="true">
              <div
                v-for="n in 3"
                :key="n"
                class="h-[78px] animate-pulse rounded-xl border border-[var(--border-default)] bg-[var(--bg-surface)]"
              />
            </div>

            <!-- Empty state -->
            <div
              v-else-if="filteredSnapshots.length === 0"
              class="flex flex-col items-center justify-center rounded-xl border border-dashed border-[var(--border-strong)] bg-[var(--bg-surface)]/45 px-5 py-10 text-center"
            >
              <span
                class="flex h-10 w-10 items-center justify-center rounded-xl bg-[var(--bg-elevated)] text-[var(--text-secondary)] shadow-sm"
              >
                <Clock class="h-5 w-5" aria-hidden="true" />
              </span>
              <p class="mt-3 text-[13px] font-semibold text-[var(--text-primary)]">
                {{ snapshots.length === 0 ? "Chưa có bản snapshot nào" : "Không có mốc phù hợp" }}
              </p>
              <p
                class="mt-1 max-w-[240px] text-[11.5px] leading-relaxed text-[var(--text-secondary)]"
              >
                {{
                  snapshots.length === 0
                    ? "Nhấn “Lưu mốc” để đánh dấu trạng thái hiện tại, hoặc tiếp tục vẽ để hệ thống tự động lưu."
                    : "Thử chuyển sang tab Tất cả để xem các mốc khác."
                }}
              </p>
            </div>

            <!-- Timeline -->
            <ol
              v-else
              class="relative space-y-2.5 before:absolute before:bottom-3 before:left-[11px] before:top-3 before:w-px before:bg-[var(--border-default)]"
            >
              <li v-for="item in filteredSnapshots" :key="item.id" class="relative pl-7">
                <!-- Timeline dot -->
                <span
                  class="absolute left-[6px] top-4 h-[11px] w-[11px] rounded-full border-2 border-[var(--bg-elevated)]"
                  :class="
                    item.label === 'Trước khi khôi phục'
                      ? 'bg-[var(--warning)]'
                      : item.isAuto
                        ? 'bg-[var(--border-strong)]'
                        : 'bg-[var(--accent-primary)]'
                  "
                  aria-hidden="true"
                />

                <div
                  class="rounded-xl border border-[var(--border-default)] bg-[var(--bg-surface)]/65 p-3 transition hover:border-[var(--border-strong)] hover:bg-[var(--bg-surface)]"
                >
                  <div class="flex items-start justify-between gap-2">
                    <div class="min-w-0 flex-1">
                      <div class="flex flex-wrap items-center gap-1.5">
                        <p class="truncate text-[12.5px] font-semibold text-[var(--text-primary)]">
                          {{ snapshotDisplayTitle(item) }}
                        </p>
                        <span
                          class="shrink-0 rounded-full px-1.5 py-0.5 text-[10px] font-semibold"
                          :class="
                            item.label === 'Trước khi khôi phục'
                              ? 'bg-[var(--warning-soft)] text-[var(--warning)]'
                              : item.isAuto
                                ? 'bg-[var(--border-default)]/75 text-[var(--text-secondary)]'
                                : 'bg-[var(--accent-soft)] text-[var(--accent-primary)]'
                          "
                        >
                          {{
                            item.label === "Trước khi khôi phục"
                              ? "Dự phòng"
                              : item.isAuto
                                ? "Tự động"
                                : "Thủ công"
                          }}
                        </span>
                      </div>

                      <div
                        class="mt-1 flex flex-wrap items-center gap-2 text-[11px] text-[var(--text-secondary)]"
                      >
                        <span :title="formatFullTime(item.createdAt)">
                          {{ formatRelativeTime(item.createdAt) }}
                        </span>
                        <span aria-hidden="true">·</span>
                        <span class="inline-flex items-center gap-1">
                          <Layers class="h-3 w-3" aria-hidden="true" />
                          {{ item.hasPayload ? `${item.nodeCount} khối` : "Chỉ có metadata" }}
                        </span>
                      </div>
                    </div>
                  </div>

                  <!-- Confirm restore bar -->
                  <div
                    v-if="confirmRestoreId === item.id"
                    class="mt-2.5 rounded-lg border border-[var(--warning)]/40 bg-[var(--warning-soft)] p-2.5 text-[11.5px]"
                  >
                    <p class="font-medium text-[var(--warning)]">
                      {{
                        isShared
                          ? "Khôi phục sẽ ghi đè thay đổi hiện tại của phòng. Tiếp tục?"
                          : "Khôi phục sẽ đưa canvas về mốc này. Hệ thống sẽ tự lưu mốc dự phòng trước khi đổi."
                      }}
                    </p>
                    <div class="mt-2 flex items-center justify-end gap-1.5">
                      <button
                        type="button"
                        class="cursor-pointer rounded-md border border-[var(--border-default)] bg-[var(--bg-elevated)] px-2.5 py-1 text-[11px] font-medium text-[var(--text-primary)] hover:bg-[var(--bg-surface)]"
                        @click="confirmRestoreId = null"
                      >
                        Hủy
                      </button>
                      <button
                        type="button"
                        class="inline-flex cursor-pointer items-center gap-1 rounded-md bg-[var(--warning)] px-2.5 py-1 text-[11px] font-semibold text-white hover:opacity-90 disabled:opacity-50"
                        :disabled="isBusy"
                        @click="confirmRestore(item.id)"
                      >
                        <Loader2 v-if="restoringId === item.id" class="h-3 w-3 animate-spin" />
                        <span>Khôi phục ngay</span>
                      </button>
                    </div>
                  </div>

                  <!-- Confirm delete bar -->
                  <div
                    v-else-if="confirmDeleteId === item.id"
                    class="mt-2.5 flex items-center justify-between gap-2 rounded-lg border border-[var(--danger)]/35 bg-[var(--danger-soft)] px-2.5 py-2 text-[11.5px]"
                  >
                    <span class="font-medium text-[var(--danger)]">Xóa bản snapshot này?</span>
                    <div class="flex items-center gap-1.5">
                      <button
                        type="button"
                        class="cursor-pointer rounded-md border border-[var(--border-default)] bg-[var(--bg-elevated)] px-2 py-0.5 text-[11px] font-medium text-[var(--text-primary)] hover:bg-[var(--bg-surface)]"
                        @click="confirmDeleteId = null"
                      >
                        Hủy
                      </button>
                      <button
                        type="button"
                        class="inline-flex cursor-pointer items-center gap-1 rounded-md bg-[var(--danger)] px-2 py-0.5 text-[11px] font-semibold text-white hover:opacity-90 disabled:opacity-50"
                        :disabled="isBusy"
                        @click="confirmDelete(item.id)"
                      >
                        <Loader2 v-if="deletingId === item.id" class="h-3 w-3 animate-spin" />
                        <span>Xóa</span>
                      </button>
                    </div>
                  </div>

                  <!-- Row actions -->
                  <div v-else class="mt-2.5 flex items-center justify-between gap-2">
                    <button
                      type="button"
                      class="inline-flex cursor-pointer items-center gap-1.5 rounded-md border border-[var(--border-default)] bg-[var(--bg-elevated)] px-2.5 py-1 text-[11.5px] font-medium text-[var(--text-primary)] transition hover:border-[var(--accent-primary)]/60 hover:text-[var(--accent-primary)] disabled:cursor-not-allowed disabled:opacity-45"
                      :disabled="!canEdit || !item.hasPayload || isBusy"
                      :title="
                        !item.hasPayload
                          ? 'Chưa có dữ liệu cục bộ cho mốc này'
                          : !canEdit
                            ? 'Bạn chỉ có quyền xem'
                            : 'Khôi phục canvas về mốc này'
                      "
                      @click="requestRestore(item)"
                    >
                      <Loader2 v-if="restoringId === item.id" class="h-3 w-3 animate-spin" />
                      <RotateCcw v-else class="h-3 w-3" />
                      <span>Khôi phục</span>
                    </button>

                    <button
                      type="button"
                      aria-label="Xóa bản snapshot"
                      title="Xóa bản snapshot"
                      class="inline-flex h-7 w-7 cursor-pointer items-center justify-center rounded-md text-[var(--text-secondary)] transition hover:bg-[var(--danger-soft)] hover:text-[var(--danger)] disabled:cursor-not-allowed disabled:opacity-40"
                      :disabled="!canEdit || isBusy"
                      @click="requestDelete(item.id)"
                    >
                      <Trash2 class="h-3.5 w-3.5" />
                    </button>
                  </div>
                </div>
              </li>
            </ol>
          </div>
        </aside>
      </div>
    </Transition>
  </Teleport>
</template>
