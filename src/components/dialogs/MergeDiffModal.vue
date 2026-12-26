<script setup lang="ts">
import { computed, reactive, watch } from "vue";
import { AlertTriangle, Check, GitMerge, Loader2, Trash2 } from "lucide-vue-next";
import type { ConflictResolutionEntry, NodeConflict } from "@drawteam/contract";

const props = defineProps<{
  open: boolean;
  conflicts: readonly NodeConflict[];
  canEdit: boolean;
  resolving?: boolean;
  error?: string | null;
}>();

const emit = defineEmits<{
  (e: "resolve", choices: ConflictResolutionEntry[]): void;
  (e: "auto-merge-all"): void;
}>();

const selections = reactive<Record<string, "keep_local" | "keep_remote">>({});

watch(
  () => props.conflicts,
  (list) => {
    const activeIds = new Set(list.map((c) => c.id));
    for (const key of Object.keys(selections)) {
      if (!activeIds.has(key)) {
        delete selections[key];
      }
    }
    for (const conflict of list) {
      if (!selections[conflict.id]) {
        selections[conflict.id] = "keep_local";
      }
    }
  },
  { immediate: true, deep: true }
);

const allSelected = computed(
  () =>
    props.conflicts.length > 0 &&
    props.conflicts.every((c) => selections[c.id] === "keep_local" || selections[c.id] === "keep_remote")
);

function formatValue(val: unknown): string {
  if (val === undefined || val === null) return "— (trống / đã xóa)";
  if (typeof val === "string") return val.length > 0 ? val : '"" (rỗng)';
  if (typeof val === "number" || typeof val === "boolean") return String(val);
  try {
    return JSON.stringify(val, null, 2);
  } catch {
    return String(val);
  }
}

function conflictKindLabel(kind: NodeConflict["kind"]): string {
  switch (kind) {
    case "edit_vs_delete":
      return "Bạn sửa · Người khác xóa";
    case "delete_vs_edit":
      return "Bạn xóa · Người khác sửa";
    default:
      return "Sửa cùng thuộc tính";
  }
}

function handleApplySelected(): void {
  if (!props.canEdit || props.resolving || !allSelected.value) return;
  const choices: ConflictResolutionEntry[] = props.conflicts.map((conflict) => ({
    conflictId: conflict.id,
    choice: selections[conflict.id] ?? "keep_local",
  }));
  emit("resolve", choices);
}

function handleAutoMergeAll(): void {
  if (!props.canEdit || props.resolving) return;
  emit("auto-merge-all");
}
</script>

<template>
  <Teleport to="body">
    <div
      v-if="open"
      class="fixed inset-0 z-50 flex items-center justify-center bg-zinc-950/55 p-4 backdrop-blur-[2px]"
      role="dialog"
      aria-modal="true"
      aria-labelledby="merge-diff-title"
    >
      <div
        class="flex max-h-[85vh] w-full max-w-3xl flex-col overflow-hidden rounded-xl border border-zinc-200 bg-white shadow-2xl"
      >
        <div class="flex items-start gap-3 border-b border-zinc-200 px-5 py-4">
          <div
            class="flex h-9 w-9 shrink-0 items-center justify-center rounded-lg bg-amber-100 text-amber-700"
          >
            <GitMerge class="h-5 w-5" />
          </div>
          <div class="min-w-0 flex-1">
            <h2 id="merge-diff-title" class="text-base font-semibold text-zinc-900">
              Phát hiện xung đột khi hợp nhất ({{ conflicts.length }})
            </h2>
            <p class="mt-0.5 text-xs text-zinc-500">
              Hai máy cùng sửa offline một thuộc tính. Thao tác vẽ tạm khóa cho đến khi bạn chọn bản
              giữ lại hoặc tự động hợp nhất.
            </p>
          </div>
        </div>

        <div class="flex-1 space-y-3 overflow-y-auto px-5 py-4">
          <div
            v-if="error"
            class="flex items-start gap-2 rounded-lg border border-red-200 bg-red-50 px-3 py-2 text-xs text-red-700"
          >
            <AlertTriangle class="mt-0.5 h-4 w-4 shrink-0" />
            <span>{{ error }}</span>
          </div>

          <div
            v-if="!canEdit"
            class="rounded-lg border border-amber-200 bg-amber-50 px-3 py-2 text-xs text-amber-800"
          >
            Bạn đang ở quyền <strong>Chỉ xem</strong> nên không thể ghi đè xung đột của phòng.
          </div>

          <article
            v-for="conflict in conflicts"
            :key="conflict.id"
            class="overflow-hidden rounded-lg border border-zinc-200 bg-zinc-50/40"
          >
            <header
              class="flex flex-wrap items-center justify-between gap-2 border-b border-zinc-200 bg-zinc-100/80 px-3.5 py-2"
            >
              <div class="flex min-w-0 items-center gap-2 text-xs">
                <span class="truncate font-semibold text-zinc-900">{{ conflict.nodeName }}</span>
                <span class="rounded bg-zinc-200/80 px-1.5 py-0.5 font-mono text-[11px] text-zinc-700">
                  {{ conflict.field }}
                </span>
                <span
                  v-if="conflict.tabId"
                  class="rounded bg-zinc-200/60 px-1.5 py-0.5 text-[11px] text-zinc-600"
                >
                  Tab {{ conflict.tabId }}
                </span>
              </div>
              <span
                class="inline-flex items-center gap-1 rounded-full px-2 py-0.5 text-[11px] font-medium"
                :class="
                  conflict.kind === 'field_modified'
                    ? 'bg-amber-100 text-amber-800'
                    : 'bg-rose-100 text-rose-800'
                "
              >
                <Trash2 v-if="conflict.kind !== 'field_modified'" class="h-3 w-3" />
                {{ conflictKindLabel(conflict.kind) }}
              </span>
            </header>

            <div class="grid grid-cols-1 gap-px bg-zinc-200 sm:grid-cols-2">
              <button
                type="button"
                class="flex flex-col gap-1.5 p-3 text-left transition"
                :class="
                  selections[conflict.id] === 'keep_local'
                    ? 'bg-emerald-50/80 ring-1 ring-inset ring-emerald-500'
                    : 'bg-white hover:bg-zinc-50'
                "
                :disabled="!canEdit || resolving"
                @click="selections[conflict.id] = 'keep_local'"
              >
                <div class="flex items-center justify-between text-[11px] font-medium">
                  <span class="text-emerald-800">Bản trên máy của bạn (Local)</span>
                  <Check
                    v-if="selections[conflict.id] === 'keep_local'"
                    class="h-3.5 w-3.5 text-emerald-600"
                  />
                </div>
                <pre
                  class="max-h-28 overflow-auto whitespace-pre-wrap break-words rounded bg-white/80 p-2 font-mono text-[11px] text-zinc-800 ring-1 ring-zinc-200/80"
                >{{ formatValue(conflict.localValue) }}</pre>
              </button>

              <button
                type="button"
                class="flex flex-col gap-1.5 p-3 text-left transition"
                :class="
                  selections[conflict.id] === 'keep_remote'
                    ? 'bg-sky-50/80 ring-1 ring-inset ring-sky-500'
                    : 'bg-white hover:bg-zinc-50'
                "
                :disabled="!canEdit || resolving"
                @click="selections[conflict.id] = 'keep_remote'"
              >
                <div class="flex items-center justify-between text-[11px] font-medium">
                  <span class="text-sky-800">Bản mới từ nhóm (Remote)</span>
                  <Check
                    v-if="selections[conflict.id] === 'keep_remote'"
                    class="h-3.5 w-3.5 text-sky-600"
                  />
                </div>
                <pre
                  class="max-h-28 overflow-auto whitespace-pre-wrap break-words rounded bg-white/80 p-2 font-mono text-[11px] text-zinc-800 ring-1 ring-zinc-200/80"
                >{{ formatValue(conflict.remoteValue) }}</pre>
              </button>
            </div>
          </article>
        </div>

        <footer
          class="flex flex-wrap items-center justify-between gap-2 border-t border-zinc-200 bg-zinc-50 px-5 py-3"
        >
          <button
            type="button"
            class="inline-flex items-center gap-1.5 rounded-lg border border-zinc-300 bg-white px-3.5 py-2 text-xs font-medium text-zinc-700 transition hover:bg-zinc-100 disabled:cursor-not-allowed disabled:opacity-50"
            :disabled="!canEdit || resolving"
            @click="handleAutoMergeAll"
          >
            Tự động cập nhật hết
          </button>
          <button
            type="button"
            class="inline-flex items-center gap-1.5 rounded-lg bg-zinc-900 px-4 py-2 text-xs font-medium text-white transition hover:bg-zinc-800 disabled:cursor-not-allowed disabled:opacity-50"
            :disabled="!canEdit || resolving || !allSelected"
            @click="handleApplySelected"
          >
            <Loader2 v-if="resolving" class="h-3.5 w-3.5 animate-spin" />
            <span>Áp dụng lựa chọn</span>
          </button>
        </footer>
      </div>
    </div>
  </Teleport>
</template>
