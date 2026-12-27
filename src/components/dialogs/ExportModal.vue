<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from "vue";
import { Loader2, X } from "lucide-vue-next";
import type { ShapeNode } from "@drawteam/contract";
import { useLocale } from "../../composables/useLocale";
import {
  estimateExportPixelSize,
  listExportableFrames,
  resolveExportTargets,
  visibleExportNodes,
  type ExportBackground,
  type ExportScale,
  type ExportScope,
  type ExportTarget,
} from "../../lib/export/pngExport";

export interface ExportPngRequest {
  targets: ExportTarget[];
  scale: ExportScale;
  background: ExportBackground;
  includeGrid: boolean;
}

const props = defineProps<{
  open: boolean;
  boardTitle: string;
  nodes: readonly ShapeNode[];
  selectedIds: readonly string[];
  exporting?: boolean;
  error?: string | null;
}>();

const emit = defineEmits<{
  (e: "close"): void;
  (e: "export", request: ExportPngRequest): void;
  (e: "clear-error"): void;
}>();

const { t } = useLocale();

const SCALES: readonly ExportScale[] = [1, 2, 3];

const scope = ref<ExportScope>("all");
const scale = ref<ExportScale>(2);
const background = ref<ExportBackground>("white");
const includeGrid = ref(false);
const selectedFrameIds = ref<Set<string>>(new Set());

const visibleNodes = computed(() => visibleExportNodes(props.nodes));
const frames = computed(() => listExportableFrames(props.nodes));
const visibleSelectedIds = computed(() => {
  const visibleSet = new Set(visibleNodes.value.map((n) => n.id));
  return props.selectedIds.filter((id) => visibleSet.has(id));
});

const hasAnyBlocks = computed(() => visibleNodes.value.length > 0);
const hasSelection = computed(() => visibleSelectedIds.value.length > 0);
const hasFrames = computed(() => frames.value.length > 0);

const checkedFrames = computed(() =>
  frames.value.filter((frame) => selectedFrameIds.value.has(frame.id))
);
const allFramesChecked = computed(
  () => frames.value.length > 0 && checkedFrames.value.length === frames.value.length
);
const someFramesChecked = computed(
  () => checkedFrames.value.length > 0 && checkedFrames.value.length < frames.value.length
);

const resolvedTargets = computed(() =>
  resolveExportTargets({
    scope: scope.value,
    nodes: props.nodes,
    selectedIds: visibleSelectedIds.value,
    frameIds: Array.from(selectedFrameIds.value),
    boardTitle: props.boardTitle,
  })
);

const exceedsSizeLimit = computed(() =>
  resolvedTargets.value.some(
    (target) => estimateExportPixelSize(target.rect, scale.value).exceedsLimit
  )
);

const canExport = computed(
  () => !props.exporting && resolvedTargets.value.length > 0 && !exceedsSizeLimit.value
);

const summaryText = computed(() => {
  if (!hasAnyBlocks.value) return t("export.emptySheet");
  if (scope.value === "frames" && checkedFrames.value.length === 0) {
    return t("export.pickAtLeastOneFrame");
  }
  const targets = resolvedTargets.value;
  if (targets.length === 0) return "";
  if (targets.length === 1) {
    const px = estimateExportPixelSize(targets[0].rect, scale.value);
    return `${px.width} × ${px.height} px`;
  }
  return t("export.multiSummary")
    .replace("{n}", String(targets.length))
    .replace("{scale}", String(scale.value));
});

const submitLabel = computed(() => {
  if (props.exporting) return t("export.exporting");
  if (scope.value === "frames") {
    const count = checkedFrames.value.length;
    if (count === 1) return t("export.exportSinglePng");
    if (count > 1) return t("export.exportMultiPng").replace("{n}", String(count));
  }
  return t("export.exportPng");
});

watch(
  () => props.open,
  (isOpen) => {
    if (!isOpen) return;
    emit("clear-error");
    selectedFrameIds.value = new Set(frames.value.map((f) => f.id));
    if (hasSelection.value) {
      scope.value = "selection";
    } else if (scope.value === "selection" || (scope.value === "frames" && !hasFrames.value)) {
      scope.value = "all";
    }
  }
);

function toggleAllFrames(checked: boolean) {
  selectedFrameIds.value = checked ? new Set(frames.value.map((f) => f.id)) : new Set();
}

function toggleFrame(frameId: string, checked: boolean) {
  const next = new Set(selectedFrameIds.value);
  if (checked) next.add(frameId);
  else next.delete(frameId);
  selectedFrameIds.value = next;
}

function handleSubmit() {
  if (!canExport.value) return;
  emit("export", {
    targets: resolvedTargets.value,
    scale: scale.value,
    background: background.value,
    includeGrid: includeGrid.value,
  });
}

function handleKeydown(event: KeyboardEvent) {
  if (!props.open || props.exporting) return;
  if (event.key === "Escape") {
    event.preventDefault();
    emit("close");
  }
}

onMounted(() => {
  window.addEventListener("keydown", handleKeydown);
});

onBeforeUnmount(() => {
  window.removeEventListener("keydown", handleKeydown);
});
</script>

<template>
  <Teleport to="body">
    <div
      v-if="open"
      class="fixed inset-0 z-50 flex items-center justify-center bg-black/45 p-4 backdrop-blur-[1px]"
      role="dialog"
      aria-modal="true"
      :aria-label="t('export.title')"
      @mousedown.self="!exporting && emit('close')"
    >
      <div
        class="w-full max-w-[440px] overflow-hidden rounded-2xl border border-[var(--border-default)] bg-[var(--bg-app)] text-[var(--text-primary)] shadow-2xl"
      >
        <!-- Header -->
        <div
          class="flex items-center justify-between border-b border-[var(--border-default)] px-5 py-3.5"
        >
          <h2 class="text-[15px] font-bold tracking-tight text-[var(--text-primary)]">
            {{ t("export.title") }}
          </h2>

          <button
            type="button"
            :disabled="exporting"
            :aria-label="t('export.close')"
            class="inline-flex h-7 w-7 cursor-pointer items-center justify-center rounded-lg text-[var(--text-secondary)] transition hover:bg-[var(--bg-surface)] hover:text-[var(--text-primary)] disabled:cursor-not-allowed disabled:opacity-50"
            @click="emit('close')"
          >
            <X class="h-4 w-4" />
          </button>
        </div>

        <!-- Body -->
        <div class="space-y-4 p-5">
          <!-- 1. Scope -->
          <div class="space-y-1.5">
            <span class="block text-xs font-semibold text-[var(--text-primary)]">
              {{ t("export.scope") }}
            </span>
            <div class="space-y-1.5 text-xs">
              <label
                class="flex items-center justify-between rounded-lg border px-3 py-2 transition"
                :class="[
                  hasAnyBlocks
                    ? 'cursor-pointer hover:border-[var(--border-strong)]'
                    : 'cursor-not-allowed opacity-50',
                  scope === 'all'
                    ? 'border-[var(--accent-primary)] bg-[var(--bg-surface)]'
                    : 'border-[var(--border-default)] bg-[var(--bg-surface)]/50',
                ]"
              >
                <span class="flex items-center gap-2">
                  <input
                    v-model="scope"
                    type="radio"
                    value="all"
                    :disabled="!hasAnyBlocks || exporting"
                    class="accent-[var(--accent-primary)]"
                  />
                  <span class="font-medium">{{ t("export.scopeAll") }}</span>
                </span>
                <span class="text-[var(--text-secondary)] tabular-nums">
                  {{ visibleNodes.length }} {{ t("export.blocksCount") }}
                </span>
              </label>

              <label
                class="flex items-center justify-between rounded-lg border px-3 py-2 transition"
                :class="[
                  hasSelection
                    ? 'cursor-pointer hover:border-[var(--border-strong)]'
                    : 'cursor-not-allowed opacity-50',
                  scope === 'selection'
                    ? 'border-[var(--accent-primary)] bg-[var(--bg-surface)]'
                    : 'border-[var(--border-default)] bg-[var(--bg-surface)]/50',
                ]"
              >
                <span class="flex items-center gap-2">
                  <input
                    v-model="scope"
                    type="radio"
                    value="selection"
                    :disabled="!hasSelection || exporting"
                    class="accent-[var(--accent-primary)]"
                  />
                  <span class="font-medium">{{ t("export.scopeSelection") }}</span>
                </span>
                <span class="text-[var(--text-secondary)] tabular-nums">
                  {{
                    hasSelection
                      ? `${visibleSelectedIds.length} ${t("export.blocksCount")}`
                      : t("export.noSelection")
                  }}
                </span>
              </label>

              <label
                class="flex items-center justify-between rounded-lg border px-3 py-2 transition"
                :class="[
                  hasFrames
                    ? 'cursor-pointer hover:border-[var(--border-strong)]'
                    : 'cursor-not-allowed opacity-50',
                  scope === 'frames'
                    ? 'border-[var(--accent-primary)] bg-[var(--bg-surface)]'
                    : 'border-[var(--border-default)] bg-[var(--bg-surface)]/50',
                ]"
              >
                <span class="flex items-center gap-2">
                  <input
                    v-model="scope"
                    type="radio"
                    value="frames"
                    :disabled="!hasFrames || exporting"
                    class="accent-[var(--accent-primary)]"
                  />
                  <span class="font-medium">{{ t("export.scopeFrames") }}</span>
                </span>
                <span class="text-[var(--text-secondary)] tabular-nums">
                  {{
                    hasFrames ? `${frames.length} ${t("export.framesCount")}` : t("export.noFrames")
                  }}
                </span>
              </label>
            </div>

            <!-- Specific Frames Checklist -->
            <div
              v-if="scope === 'frames' && hasFrames"
              class="rounded-lg border border-[var(--border-default)] bg-[var(--bg-surface)]/60 p-2"
            >
              <label
                class="flex cursor-pointer items-center justify-between border-b border-[var(--border-default)] px-1.5 pb-1.5 text-xs font-semibold text-[var(--text-primary)]"
              >
                <span class="flex items-center gap-2">
                  <input
                    type="checkbox"
                    :checked="allFramesChecked"
                    :indeterminate="someFramesChecked"
                    :disabled="exporting"
                    class="h-3.5 w-3.5 accent-[var(--accent-primary)]"
                    @change="toggleAllFrames(($event.target as HTMLInputElement).checked)"
                  />
                  <span>{{ t("export.selectAllFrames") }}</span>
                </span>
                <span class="font-mono text-[11px] font-normal text-[var(--text-secondary)]">
                  {{ checkedFrames.length }}/{{ frames.length }}
                </span>
              </label>

              <div class="mt-1.5 max-h-36 space-y-0.5 overflow-y-auto pr-0.5 text-xs">
                <label
                  v-for="frame in frames"
                  :key="frame.id"
                  class="flex cursor-pointer items-center justify-between gap-2 rounded-md px-1.5 py-1 transition hover:bg-[var(--bg-app)]"
                >
                  <span class="flex min-w-0 items-center gap-2">
                    <input
                      type="checkbox"
                      :checked="selectedFrameIds.has(frame.id)"
                      :disabled="exporting"
                      class="h-3.5 w-3.5 shrink-0 accent-[var(--accent-primary)]"
                      @change="toggleFrame(frame.id, ($event.target as HTMLInputElement).checked)"
                    />
                    <span class="truncate font-medium text-[var(--text-primary)]">
                      {{ frame.label }}
                    </span>
                  </span>
                  <span class="shrink-0 font-mono text-[11px] text-[var(--text-secondary)]">
                    {{ frame.width }}×{{ frame.height }}
                  </span>
                </label>
              </div>
            </div>
          </div>

          <!-- 2. Scale -->
          <div class="space-y-1.5">
            <span class="block text-xs font-semibold text-[var(--text-primary)]">
              {{ t("export.scale") }}
            </span>
            <div class="grid grid-cols-3 gap-1.5 text-xs">
              <button
                v-for="s in SCALES"
                :key="s"
                type="button"
                :disabled="exporting"
                class="cursor-pointer rounded-lg border py-1.5 transition disabled:cursor-not-allowed disabled:opacity-50"
                :class="
                  scale === s
                    ? 'border-[var(--primary)] bg-[var(--primary)] font-semibold text-[var(--primary-fg)]'
                    : 'border-[var(--border-default)] bg-[var(--bg-surface)] font-medium text-[var(--text-secondary)] hover:border-[var(--border-strong)] hover:text-[var(--text-primary)]'
                "
                @click="scale = s"
              >
                {{ s }}x
              </button>
            </div>
          </div>

          <!-- 3. Background -->
          <div class="space-y-1.5">
            <span class="block text-xs font-semibold text-[var(--text-primary)]">
              {{ t("export.background") }}
            </span>
            <div class="grid grid-cols-2 gap-1.5 text-xs">
              <button
                type="button"
                :disabled="exporting"
                class="flex cursor-pointer items-center justify-center gap-1.5 rounded-lg border py-1.5 transition disabled:cursor-not-allowed disabled:opacity-50"
                :class="
                  background === 'white'
                    ? 'border-[var(--accent-primary)] bg-[var(--bg-surface)] font-semibold text-[var(--text-primary)]'
                    : 'border-[var(--border-default)] bg-[var(--bg-surface)]/50 font-medium text-[var(--text-secondary)] hover:border-[var(--border-strong)] hover:text-[var(--text-primary)]'
                "
                @click="background = 'white'"
              >
                <span class="h-3.5 w-3.5 rounded-sm border border-zinc-300 bg-white" />
                <span>{{ t("export.bgWhite") }}</span>
              </button>

              <button
                type="button"
                :disabled="exporting"
                class="flex cursor-pointer items-center justify-center gap-1.5 rounded-lg border py-1.5 transition disabled:cursor-not-allowed disabled:opacity-50"
                :class="
                  background === 'transparent'
                    ? 'border-[var(--accent-primary)] bg-[var(--bg-surface)] font-semibold text-[var(--text-primary)]'
                    : 'border-[var(--border-default)] bg-[var(--bg-surface)]/50 font-medium text-[var(--text-secondary)] hover:border-[var(--border-strong)] hover:text-[var(--text-primary)]'
                "
                @click="background = 'transparent'"
              >
                <span class="export-checkerboard h-3.5 w-3.5 rounded-sm border border-zinc-400" />
                <span>{{ t("export.bgTransparent") }}</span>
              </button>
            </div>
          </div>

          <!-- 4. Include Grid -->
          <div
            class="flex items-center justify-between rounded-lg border border-[var(--border-default)] bg-[var(--bg-surface)]/50 px-3 py-2"
          >
            <span class="text-xs font-medium text-[var(--text-primary)]">
              {{ t("export.includeGrid") }}
            </span>
            <button
              type="button"
              role="switch"
              :aria-checked="includeGrid"
              :disabled="exporting"
              class="relative inline-flex h-5 w-9 cursor-pointer items-center rounded-full transition disabled:cursor-not-allowed disabled:opacity-50"
              :class="includeGrid ? 'bg-[var(--accent-primary)]' : 'bg-[var(--border-strong)]'"
              @click="includeGrid = !includeGrid"
            >
              <span
                class="inline-block h-3.5 w-3.5 rounded-full bg-white shadow-xs transition-transform"
                :class="includeGrid ? 'translate-x-[18px]' : 'translate-x-1'"
              />
            </button>
          </div>

          <p v-if="exceedsSizeLimit" role="alert" class="text-[11px] text-[var(--danger-text)]">
            {{ t("export.tooLarge") }}
          </p>
          <p v-else-if="error" role="alert" class="text-[11px] text-[var(--danger-text)]">
            {{ error }}
          </p>

          <!-- Footer -->
          <div
            class="flex items-center justify-between gap-3 border-t border-[var(--border-default)] pt-3.5"
          >
            <span class="truncate font-mono text-[11px] text-[var(--text-secondary)]">
              {{ summaryText }}
            </span>
            <div class="flex shrink-0 items-center gap-2">
              <button
                type="button"
                :disabled="exporting"
                class="h-8 cursor-pointer rounded-lg border border-[var(--border-default)] bg-transparent px-3.5 text-xs font-medium text-[var(--text-primary)] transition hover:bg-[var(--bg-surface)] disabled:cursor-not-allowed disabled:opacity-50"
                @click="emit('close')"
              >
                {{ t("export.cancel") }}
              </button>
              <button
                type="button"
                :disabled="!canExport"
                class="inline-flex h-8 cursor-pointer items-center gap-1.5 rounded-lg bg-[var(--primary)] px-4 text-xs font-semibold text-[var(--primary-fg)] transition hover:opacity-90 disabled:cursor-not-allowed disabled:opacity-45"
                @click="handleSubmit"
              >
                <Loader2 v-if="exporting" class="h-3.5 w-3.5 animate-spin" aria-hidden="true" />
                <span>{{ submitLabel }}</span>
              </button>
            </div>
          </div>
        </div>
      </div>
    </div>
  </Teleport>
</template>

<style scoped>
.export-checkerboard {
  background-image:
    linear-gradient(45deg, rgba(128, 128, 128, 0.28) 25%, transparent 25%),
    linear-gradient(-45deg, rgba(128, 128, 128, 0.28) 25%, transparent 25%),
    linear-gradient(45deg, transparent 75%, rgba(128, 128, 128, 0.28) 75%),
    linear-gradient(-45deg, transparent 75%, rgba(128, 128, 128, 0.28) 75%);
  background-size: 8px 8px;
  background-position:
    0 0,
    0 4px,
    4px -4px,
    -4px 0;
}
</style>
