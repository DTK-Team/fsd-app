<script setup lang="ts">
import { nextTick, ref, watch } from "vue";
import {
  ArrowLeft,
  Download,
  PanelLeft,
  PanelRight,
  Plus,
  Redo2,
  Share2,
  Undo2,
  X,
} from "lucide-vue-next";

export interface EditorDocTab {
  id: string;
  title: string;
  dirty?: boolean;
}

export interface CollaboratorAvatar {
  id: string;
  initials: string;
  name: string;
  color: string;
}

const props = withDefaults(
  defineProps<{
    tabs: EditorDocTab[];
    activeTabId: string;
    leftCollapsed: boolean;
    rightCollapsed: boolean;
    canEdit?: boolean;
    canUndo?: boolean;
    canRedo?: boolean;
    isShared?: boolean;
    collaborators?: CollaboratorAvatar[];
  }>(),
  {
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
  (e: "select-tab", tabId: string): void;
  (e: "close-tab", tabId: string): void;
  (e: "rename-tab", tabId: string, title: string): void;
  (e: "new-tab"): void;
  (e: "share"): void;
  (e: "export"): void;
}>();

const tabStripRef = ref<HTMLDivElement | null>(null);
const tabButtonRefs = new Map<string, HTMLButtonElement>();
const editingTabId = ref<string | null>(null);
const editingTitle = ref("");
const renameInputRef = ref<HTMLInputElement | HTMLInputElement[] | null>(null);
const isComposing = ref(false);

function setTabRef(tabId: string, el: unknown) {
  if (el instanceof HTMLButtonElement) {
    tabButtonRefs.set(tabId, el);
  } else {
    tabButtonRefs.delete(tabId);
  }
}

function startRename(tab: EditorDocTab) {
  if (!props.canEdit) return;
  editingTabId.value = tab.id;
  editingTitle.value = tab.title.replace(/\.fsd$/i, "");
  isComposing.value = false;
  void nextTick(() => {
    const input = Array.isArray(renameInputRef.value)
      ? renameInputRef.value[0]
      : renameInputRef.value;
    input?.focus();
    input?.select();
  });
}

function cancelRename() {
  editingTabId.value = null;
  editingTitle.value = "";
  isComposing.value = false;
}

function commitRename() {
  const id = editingTabId.value;
  if (!id) return;
  const nextTitle = editingTitle.value
    .trim()
    .replace(/\.fsd$/i, "")
    .trim();
  const current = props.tabs.find((t) => t.id === id);
  cancelRename();
  if (!current || !nextTitle) return;
  const currentBase = current.title.replace(/\.fsd$/i, "").trim();
  if (nextTitle === currentBase) return;
  emit("rename-tab", id, nextTitle);
}

function onRenameKeydown(e: KeyboardEvent) {
  if (e.isComposing || isComposing.value) return;
  if (e.key === "Enter") {
    e.preventDefault();
    commitRename();
  } else if (e.key === "Escape") {
    e.preventDefault();
    cancelRename();
  }
}

function scrollActiveTabIntoView() {
  const target = tabButtonRefs.get(props.activeTabId);
  target?.scrollIntoView({ behavior: "smooth", block: "nearest", inline: "nearest" });
}

function handleTabWheel(e: WheelEvent) {
  const el = tabStripRef.value;
  if (!el || el.scrollWidth <= el.clientWidth) return;
  const delta = Math.abs(e.deltaY) > Math.abs(e.deltaX) ? e.deltaY : e.deltaX;
  if (delta === 0) return;
  e.preventDefault();
  el.scrollLeft += delta;
}

watch(
  () => [props.activeTabId, props.tabs.length],
  () => {
    void nextTick(scrollActiveTabIntoView);
  },
  { immediate: true }
);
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

    <!-- Giữa: Thanh tab .fsd căn trái, cuộn ngang mượt + nút + -->
    <div class="flex min-w-0 flex-1 items-center gap-1">
      <div
        ref="tabStripRef"
        role="tablist"
        aria-label="Danh sách tệp .fsd đang mở"
        class="doc-tabs flex min-w-0 items-center gap-1 overflow-x-auto py-0.5"
        @wheel="handleTabWheel"
      >
        <template v-for="tab in tabs" :key="tab.id">
          <div
            v-if="editingTabId === tab.id"
            role="tab"
            :aria-selected="tab.id === activeTabId"
            class="inline-flex h-[30px] max-w-[210px] shrink-0 items-center gap-1 rounded-md border border-[var(--accent-primary)] bg-[var(--bg-surface)] px-2 text-xs font-medium"
          >
            <input
              ref="renameInputRef"
              v-model="editingTitle"
              type="text"
              aria-label="Đổi tên tệp .fsd"
              class="w-[140px] min-w-[70px] bg-transparent text-xs font-medium text-[var(--text-primary)] outline-none"
              @compositionstart="isComposing = true"
              @compositionend="isComposing = false"
              @keydown="onRenameKeydown"
              @blur="commitRename"
            />
            <span class="shrink-0 text-[var(--text-secondary)]">.fsd</span>
          </div>
          <button
            v-else
            :ref="(el) => setTabRef(tab.id, el)"
            type="button"
            role="tab"
            :aria-selected="tab.id === activeTabId"
            :title="canEdit ? `${tab.title} — Nhấp đúp để đổi tên` : tab.title"
            class="group inline-flex h-[30px] max-w-[190px] shrink-0 cursor-pointer items-center gap-1.5 rounded-md border px-2.5 text-xs font-medium transition"
            :class="
              tab.id === activeTabId
                ? 'border-[var(--border-strong)] bg-[var(--bg-surface)] text-[var(--text-primary)]'
                : 'border-transparent bg-transparent text-[var(--text-secondary)] hover:border-[var(--border-default)] hover:bg-[var(--bg-surface)] hover:text-[var(--text-primary)]'
            "
            @click="emit('select-tab', tab.id)"
            @dblclick.stop="startRename(tab)"
          >
            <span class="truncate">{{ tab.title }}</span>
            <span
              v-if="tab.dirty"
              class="h-1.5 w-1.5 shrink-0 rounded-full bg-[var(--accent-primary)]"
              aria-label="Chưa lưu"
            />
            <span
              role="button"
              tabindex="-1"
              :aria-label="`Đóng ${tab.title}`"
              class="ml-0.5 inline-flex h-4 w-4 shrink-0 items-center justify-center rounded text-[var(--text-secondary)] opacity-70 transition hover:bg-[var(--bg-canvas)] hover:text-[var(--text-primary)] hover:opacity-100"
              @click.stop="emit('close-tab', tab.id)"
            >
              <X class="h-3 w-3" />
            </span>
          </button>
        </template>
      </div>

      <button
        type="button"
        title="Mở tệp mới"
        aria-label="Mở tệp mới"
        :disabled="!canEdit"
        class="inline-flex h-[30px] w-[30px] shrink-0 cursor-pointer items-center justify-center rounded-md border border-[var(--border-default)] bg-[var(--bg-app)] text-[var(--text-secondary)] transition hover:bg-[var(--bg-surface)] hover:text-[var(--text-primary)] disabled:cursor-not-allowed disabled:opacity-40"
        @click="emit('new-tab')"
      >
        <Plus class="h-3.5 w-3.5" />
      </button>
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

<style scoped>
.doc-tabs {
  scrollbar-width: none;
}
.doc-tabs::-webkit-scrollbar {
  display: none;
}
</style>
