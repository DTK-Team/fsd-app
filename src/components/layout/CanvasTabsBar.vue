<script setup lang="ts">
import { nextTick, ref, watch } from "vue";
import { LayoutTemplate, Plus, X } from "lucide-vue-next";
import type { BoardTabEntry } from "../../lib/workspace/boardTabs";

const props = withDefaults(
  defineProps<{
    tabs: readonly BoardTabEntry[];
    activeTabId: string;
    canEdit?: boolean;
  }>(),
  {
    canEdit: true,
  }
);

const emit = defineEmits<{
  (e: "select-tab", tabId: string): void;
  (e: "add-tab"): void;
  (e: "rename-tab", tabId: string, title: string): void;
  (e: "remove-tab", tabId: string): void;
}>();

const stripRef = ref<HTMLDivElement | null>(null);
const tabRefs = new Map<string, HTMLButtonElement>();
const editingTabId = ref<string | null>(null);
const editingTitle = ref("");
const renameInputRef = ref<HTMLInputElement | HTMLInputElement[] | null>(null);
const isComposing = ref(false);

function setTabRef(tabId: string, el: unknown): void {
  if (el instanceof HTMLButtonElement) {
    tabRefs.set(tabId, el);
  } else {
    tabRefs.delete(tabId);
  }
}

function startRename(tab: BoardTabEntry): void {
  if (!props.canEdit) return;
  editingTabId.value = tab.id;
  editingTitle.value = tab.title;
  isComposing.value = false;
  void nextTick(() => {
    const input = Array.isArray(renameInputRef.value)
      ? renameInputRef.value[0]
      : renameInputRef.value;
    input?.focus();
    input?.select();
  });
}

function cancelRename(): void {
  editingTabId.value = null;
  editingTitle.value = "";
  isComposing.value = false;
}

function commitRename(): void {
  const id = editingTabId.value;
  if (!id) return;
  const nextTitle = editingTitle.value.trim();
  const current = props.tabs.find((t) => t.id === id);
  cancelRename();
  if (!current || !nextTitle || nextTitle === current.title) return;
  emit("rename-tab", id, nextTitle);
}

function onRenameKeydown(e: KeyboardEvent): void {
  if (e.isComposing || isComposing.value) return;
  if (e.key === "Enter") {
    e.preventDefault();
    commitRename();
  } else if (e.key === "Escape") {
    e.preventDefault();
    cancelRename();
  }
}

function handleWheel(e: WheelEvent): void {
  const el = stripRef.value;
  if (!el || el.scrollWidth <= el.clientWidth) return;
  const delta = Math.abs(e.deltaY) > Math.abs(e.deltaX) ? e.deltaY : e.deltaX;
  if (delta === 0) return;
  e.preventDefault();
  el.scrollLeft += delta;
}

watch(
  () => [props.activeTabId, props.tabs.length],
  () => {
    void nextTick(() => {
      tabRefs.get(props.activeTabId)?.scrollIntoView({
        behavior: "smooth",
        block: "nearest",
        inline: "nearest",
      });
    });
  }
);
</script>

<template>
  <div
    class="flex h-9 shrink-0 items-center justify-between gap-2 border-b border-[var(--border-default)] bg-[var(--bg-app)] px-2"
  >
    <div class="flex min-w-0 flex-1 items-center gap-0.5">
      <div
        ref="stripRef"
        role="tablist"
        aria-label="Các tab trong tệp"
        class="page-tabs-scroll flex min-w-0 items-center overflow-x-auto"
        @wheel="handleWheel"
      >
        <template v-for="tab in tabs" :key="tab.id">
          <div
            v-if="editingTabId === tab.id"
            role="tab"
            :aria-selected="tab.id === activeTabId"
            class="flex h-9 shrink-0 items-center border-b-2 border-[var(--primary)] bg-[var(--bg-canvas)] px-2.5"
          >
            <input
              ref="renameInputRef"
              v-model="editingTitle"
              type="text"
              aria-label="Đổi tên tab"
              class="w-28 min-w-[60px] bg-transparent text-xs font-medium text-[var(--text-primary)] outline-none"
              @compositionstart="isComposing = true"
              @compositionend="isComposing = false"
              @keydown="onRenameKeydown"
              @blur="commitRename"
            />
          </div>

          <button
            v-else
            :ref="(el) => setTabRef(tab.id, el)"
            type="button"
            role="tab"
            :aria-selected="tab.id === activeTabId"
            :title="canEdit ? `${tab.title} — Nhấp đúp để đổi tên` : tab.title"
            class="group relative flex h-9 max-w-[180px] shrink-0 cursor-pointer items-center gap-1.5 border-b-2 px-3 text-xs transition"
            :class="
              tab.id === activeTabId
                ? 'border-[var(--primary)] bg-[var(--bg-canvas)] font-medium text-[var(--text-primary)]'
                : 'border-transparent text-[var(--text-secondary)] hover:bg-[var(--bg-surface)] hover:text-[var(--text-primary)]'
            "
            @click="emit('select-tab', tab.id)"
            @dblclick.stop="startRename(tab)"
          >
            <LayoutTemplate class="h-3 w-3 shrink-0 opacity-75" aria-hidden="true" />
            <span class="truncate">{{ tab.title }}</span>
            <span
              v-if="canEdit && tabs.length > 1"
              role="button"
              tabindex="-1"
              :aria-label="`Xóa tab ${tab.title}`"
              :title="`Xóa tab ${tab.title}`"
              class="ml-0.5 inline-flex h-4 w-4 shrink-0 items-center justify-center rounded text-[var(--text-secondary)] transition hover:bg-[var(--border-default)] hover:text-[var(--text-primary)]"
              :class="
                tab.id === activeTabId
                  ? 'opacity-70 hover:opacity-100'
                  : 'opacity-0 group-hover:opacity-80'
              "
              @click.stop="emit('remove-tab', tab.id)"
            >
              <X class="h-2.5 w-2.5" />
            </span>
          </button>
        </template>
      </div>

      <button
        v-if="canEdit"
        type="button"
        title="Thêm tab mới"
        aria-label="Thêm tab mới"
        class="ml-1 inline-flex h-6 w-6 shrink-0 cursor-pointer items-center justify-center rounded-md text-[var(--text-secondary)] transition hover:bg-[var(--bg-surface)] hover:text-[var(--text-primary)]"
        @click="emit('add-tab')"
      >
        <Plus class="h-3.5 w-3.5" />
      </button>
    </div>

    <div class="flex shrink-0 items-center gap-2 pr-1 text-[11px] text-[var(--text-secondary)]">
      <span class="tabular-nums">{{ tabs.length }} tab</span>
      <span
        v-if="!canEdit"
        class="rounded border border-[var(--border-default)] bg-[var(--bg-surface)] px-1.5 py-0.5 text-[10px] font-medium"
      >
        Chỉ xem
      </span>
    </div>
  </div>
</template>

<style scoped>
.page-tabs-scroll {
  scrollbar-width: none;
}

.page-tabs-scroll::-webkit-scrollbar {
  display: none;
}
</style>
