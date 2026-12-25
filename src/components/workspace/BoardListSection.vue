<script setup lang="ts">
import { nextTick, ref } from "vue";
import { ChevronDown, MoreHorizontal, Pencil, Plus, RefreshCw, Trash2, X } from "lucide-vue-next";
import WorkspaceItemIcon from "./WorkspaceItemIcon.vue";
import type {
  WorkspaceBoardItem,
  WorkspaceFilter,
  WorkspaceViewMode,
} from "../../composables/useBoards";
import { formatDateTime } from "../../lib/format";

defineProps<{
  loading: boolean;
  error: string | null;
  activeFilter: WorkspaceFilter;
  activeView: WorkspaceViewMode;
  filteredItems: readonly WorkspaceBoardItem[];
  teamGroups: readonly [string, WorkspaceBoardItem[]][];
}>();

const emit = defineEmits<{
  (e: "retry"): void;
  (e: "open-board", item: WorkspaceBoardItem, tabId?: string): void;
  (e: "rename-board", item: WorkspaceBoardItem, nextTitle: string): void;
  (e: "delete-board", item: WorkspaceBoardItem): void;
  (e: "create-team-tab", item: WorkspaceBoardItem): void;
  (e: "delete-team-tab", item: WorkspaceBoardItem, tabId: string): void;
  (e: "open-access", item: WorkspaceBoardItem): void;
}>();

const collapsedSpaces = ref<Record<string, boolean>>({});
const editingBoardId = ref<string | null>(null);
const editingTitle = ref("");
const renameInputRef = ref<HTMLInputElement | HTMLInputElement[] | null>(null);
const isComposing = ref(false);

function displayName(name: string): string {
  return name.replace(/\.fsd$/i, "");
}

function spaceTypeLabel(item: WorkspaceBoardItem): string {
  return item.space === "team" ? "Team Space" : "Solo (Local)";
}

function toggleSpaceCollapse(boardId: string): void {
  if (editingBoardId.value === boardId) return;
  collapsedSpaces.value[boardId] = !collapsedSpaces.value[boardId];
}

function startRename(item: WorkspaceBoardItem): void {
  editingBoardId.value = item.id;
  editingTitle.value = displayName(item.name);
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
  editingBoardId.value = null;
  editingTitle.value = "";
  isComposing.value = false;
}

function commitRename(item: WorkspaceBoardItem): void {
  if (editingBoardId.value !== item.id) return;
  const nextTitle = editingTitle.value
    .trim()
    .replace(/\.fsd$/i, "")
    .trim();
  const currentBase = displayName(item.name).trim();
  cancelRename();
  if (!nextTitle || nextTitle === currentBase) return;
  emit("rename-board", item, nextTitle);
}

function onRenameKeydown(event: KeyboardEvent, item: WorkspaceBoardItem): void {
  if (event.isComposing || isComposing.value) return;
  if (event.key === "Enter") {
    event.preventDefault();
    commitRename(item);
  } else if (event.key === "Escape") {
    event.preventDefault();
    cancelRename();
  }
}
</script>

<template>
  <div v-if="loading" class="grid-view" aria-busy="true">
    <div
      v-for="i in 3"
      :key="i"
      class="h-44 animate-pulse rounded-xl border border-[var(--border-default)] bg-[var(--bg-surface)]"
    />
  </div>

  <div
    v-else-if="error"
    role="alert"
    class="flex items-center justify-between gap-3 rounded-xl border border-[var(--danger)] bg-[var(--danger-soft)] px-4 py-3 text-sm text-[var(--danger)]"
  >
    <span>{{ error }}</span>
    <button
      type="button"
      class="inline-flex cursor-pointer items-center gap-1.5 rounded-md border border-[var(--danger)] px-2.5 py-1 text-xs font-medium"
      @click="emit('retry')"
    >
      <RefreshCw class="h-3.5 w-3.5" />
      Thử lại
    </button>
  </div>

  <div v-else-if="filteredItems.length === 0" class="empty-state">
    <div class="empty-title">Chưa có tệp .fsd nào khớp</div>
    <div class="empty-desc">Tạo tệp mới ở góc trên hoặc mở phòng P2P bằng mã mời.</div>
  </div>

  <div v-else-if="activeFilter === 'team'" class="space-grid">
    <section
      v-for="item in filteredItems"
      :key="item.id"
      class="space-node"
      :class="{ collapsed: collapsedSpaces[item.id] }"
    >
      <div
        class="space-header"
        role="button"
        tabindex="0"
        :aria-expanded="!collapsedSpaces[item.id]"
        @click="toggleSpaceCollapse(item.id)"
        @keydown.enter.self="toggleSpaceCollapse(item.id)"
        @keydown.space.prevent.self="toggleSpaceCollapse(item.id)"
      >
        <div class="space-header-left">
          <span class="space-chevron" aria-hidden="true">
            <ChevronDown class="h-3.5 w-3.5" :stroke-width="1.75" />
          </span>
          <span class="space-box" aria-hidden="true">
            <WorkspaceItemIcon :kind="collapsedSpaces[item.id] ? 'space' : 'space-open'" />
          </span>
          <input
            v-if="editingBoardId === item.id"
            ref="renameInputRef"
            v-model="editingTitle"
            type="text"
            aria-label="Đổi tên tệp Team Space"
            class="space-title-input"
            @click.stop
            @compositionstart="isComposing = true"
            @compositionend="isComposing = false"
            @keydown="onRenameKeydown($event, item)"
            @blur="commitRename(item)"
          />
          <button
            v-else
            type="button"
            class="space-title cursor-pointer truncate border-0 bg-transparent p-0 text-left hover:underline"
            :title="`Mở ${displayName(item.name)} — Nhấp đúp để đổi tên`"
            @click.stop="emit('open-board', item, item.tabs[0]?.id)"
            @dblclick.stop="startRename(item)"
          >
            {{ displayName(item.name) }}
          </button>
          <span v-if="editingBoardId !== item.id" class="space-meta-inline">
            {{ item.tabs.length }} tab ·
            {{ item.peersOnline > 0 ? `${item.peersOnline} online` : "Chưa mở phòng" }}
          </span>
        </div>
        <div class="space-header-actions">
          <span class="role-badge mr-1" :class="{ edit: item.role === 'Can edit' }">{{
            item.role
          }}</span>
          <button
            type="button"
            class="space-add-btn"
            :aria-label="`Đổi tên ${displayName(item.name)}`"
            :title="`Đổi tên ${displayName(item.name)}`"
            @click.stop="startRename(item)"
          >
            <Pencil class="h-3.5 w-3.5" />
          </button>
          <button
            type="button"
            class="space-add-btn"
            :aria-label="`Thêm tab mới trong ${displayName(item.name)}`"
            :title="`Thêm tab mới trong ${displayName(item.name)}`"
            @click.stop="emit('create-team-tab', item)"
          >
            <Plus class="h-3.5 w-3.5" />
          </button>
          <button
            type="button"
            class="space-gear"
            :aria-label="`Tùy chọn ${displayName(item.name)}`"
            :title="`Quản lý quyền ${displayName(item.name)}`"
            @click.stop="emit('open-access', item)"
          >
            <MoreHorizontal class="h-4 w-4" />
          </button>
          <button
            type="button"
            class="delete-btn"
            :title="`Xóa ${displayName(item.name)}`"
            :aria-label="`Xóa ${displayName(item.name)}`"
            @click.stop="emit('delete-board', item)"
          >
            <Trash2 class="h-3.5 w-3.5" />
          </button>
        </div>
      </div>

      <div v-if="activeView === 'grid'" class="space-children space-children--grid">
        <div
          v-for="(tab, idx) in item.tabs"
          :key="tab.id"
          class="board-card"
          role="button"
          tabindex="0"
          @click="emit('open-board', item, tab.id)"
          @keydown.enter="emit('open-board', item, tab.id)"
          @keydown.space.prevent="emit('open-board', item, tab.id)"
        >
          <div class="board-preview" aria-hidden="true">
            <div class="wire-mock">
              <div class="wire-bar" />
              <div class="wire-cols">
                <div class="wire-box" />
                <div class="wire-box" />
              </div>
            </div>
          </div>
          <div class="board-body">
            <div class="board-top">
              <span class="file-cell">
                <span class="file-icon" aria-hidden="true">
                  <WorkspaceItemIcon kind="board" />
                </span>
                <span class="file-name">{{ tab.title }}</span>
              </span>
              <button
                v-if="item.tabs.length > 1"
                type="button"
                class="delete-btn"
                :title="`Xóa tab ${tab.title}`"
                :aria-label="`Xóa tab ${tab.title}`"
                @click.stop="emit('delete-team-tab', item, tab.id)"
              >
                <X class="h-3.5 w-3.5" :stroke-width="1.75" />
              </button>
            </div>
            <div class="board-foot">
              <span class="tabular-nums">Tab {{ idx + 1 }}</span>
              <span class="peer" :class="{ live: item.peersOnline > 0 }">
                <span class="peer-dot" />
                {{ item.peersOnline > 0 ? `${item.peersOnline} online` : "Offline" }}
              </span>
            </div>
          </div>
        </div>
      </div>

      <div v-else class="space-children">
        <div
          v-for="(tab, idx) in item.tabs"
          :key="tab.id"
          class="space-doc-row"
          role="button"
          tabindex="0"
          @click="emit('open-board', item, tab.id)"
          @keydown.enter="emit('open-board', item, tab.id)"
          @keydown.space.prevent="emit('open-board', item, tab.id)"
        >
          <span class="file-cell">
            <span class="file-icon" aria-hidden="true">
              <WorkspaceItemIcon kind="board" />
            </span>
            <span class="file-name">{{ tab.title }}</span>
          </span>
          <span class="space-doc-right">
            <span class="text-[11px] text-[var(--text-secondary)] tabular-nums">
              Tab {{ idx + 1 }}
            </span>
            <button
              v-if="item.tabs.length > 1"
              type="button"
              class="delete-btn"
              :title="`Xóa tab ${tab.title}`"
              :aria-label="`Xóa tab ${tab.title}`"
              @click.stop="emit('delete-team-tab', item, tab.id)"
            >
              <X class="h-3.5 w-3.5" :stroke-width="1.75" />
            </button>
          </span>
        </div>
      </div>
    </section>
  </div>

  <div v-else-if="activeView === 'list'" class="table-wrap">
    <table>
      <thead>
        <tr>
          <th>Tên</th>
          <th>Space</th>
          <th>Quyền</th>
          <th>Peer online</th>
          <th>Cập nhật</th>
          <th class="action-col" aria-label="Thao tác" />
        </tr>
      </thead>
      <tbody>
        <tr
          v-for="item in filteredItems"
          :key="item.id"
          tabindex="0"
          @click="emit('open-board', item)"
          @keydown.enter="emit('open-board', item)"
          @keydown.space.prevent="emit('open-board', item)"
        >
          <td>
            <div class="file-cell">
              <span class="file-icon" aria-hidden="true">
                <WorkspaceItemIcon :kind="item.space === 'team' ? 'space' : 'board'" />
              </span>
              <span class="file-name">{{ displayName(item.name) }}</span>
            </div>
          </td>
          <td>
            <span class="space-tag">{{ spaceTypeLabel(item) }}</span>
          </td>
          <td>
            <span class="role-badge" :class="{ edit: item.role === 'Can edit' }">{{
              item.role
            }}</span>
          </td>
          <td>
            <span v-if="item.space === 'solo'" class="peer">
              <span class="peer-dot" />
              Local
            </span>
            <span v-else class="peer" :class="{ live: item.peersOnline > 0 }">
              <span class="peer-dot" />
              {{ item.peersOnline > 0 ? `${item.peersOnline} online` : "Offline" }}
            </span>
          </td>
          <td class="updated-cell">{{ formatDateTime(item.updatedAt) }}</td>
          <td class="action-col">
            <button
              type="button"
              class="delete-btn"
              :title="`Xóa ${displayName(item.name)}`"
              :aria-label="`Xóa ${displayName(item.name)}`"
              @click.stop="emit('delete-board', item)"
            >
              <Trash2 class="h-3.5 w-3.5" />
            </button>
          </td>
        </tr>
      </tbody>
    </table>
  </div>

  <div v-else class="grid-view">
    <div
      v-for="item in filteredItems"
      :key="item.id"
      class="board-card"
      role="button"
      tabindex="0"
      @click="emit('open-board', item)"
      @keydown.enter="emit('open-board', item)"
      @keydown.space.prevent="emit('open-board', item)"
    >
      <div class="board-preview" aria-hidden="true">
        <div class="wire-mock">
          <div class="wire-bar" />
          <div class="wire-cols">
            <div class="wire-box" />
            <div class="wire-box" />
          </div>
        </div>
      </div>
      <div class="board-body">
        <div class="board-top">
          <span class="file-name">{{ displayName(item.name) }}</span>
          <span class="role-badge" :class="{ edit: item.role === 'Can edit' }">{{
            item.role
          }}</span>
        </div>
        <div class="board-foot">
          <span>{{ spaceTypeLabel(item) }}</span>
          <span class="card-foot-right">
            <span v-if="item.space === 'solo'" class="peer">
              <span class="peer-dot" />
              Local
            </span>
            <span v-else class="peer live">
              <span class="peer-dot" />
              {{ item.peersOnline }} online
            </span>
            <button
              type="button"
              class="delete-btn"
              :title="`Xóa ${displayName(item.name)}`"
              :aria-label="`Xóa ${displayName(item.name)}`"
              @click.stop="emit('delete-board', item)"
            >
              <Trash2 class="h-3.5 w-3.5" />
            </button>
          </span>
        </div>
      </div>
    </div>
  </div>
</template>

<style scoped>
.space-grid {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  align-items: start;
  gap: 14px;
}

.space-node {
  border: 1px solid var(--border-default);
  border-radius: 12px;
  background: var(--bg-app);
  overflow: hidden;
  display: flex;
  flex-direction: column;
}

.space-header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  padding: 11px 14px;
  background: var(--bg-canvas);
  border-bottom: 1px solid var(--border-default);
  cursor: pointer;
  user-select: none;
}

.space-header:hover {
  background: var(--bg-surface);
}

.space-header:focus-visible {
  outline: 2px solid var(--accent-primary);
  outline-offset: -2px;
}

.space-header-left {
  display: flex;
  align-items: center;
  gap: 8px;
  min-width: 0;
  flex: 1;
}

.space-chevron {
  width: 14px;
  height: 14px;
  color: var(--text-secondary);
  display: inline-flex;
  align-items: center;
  justify-content: center;
  flex-shrink: 0;
  transition:
    transform 120ms ease,
    color 120ms ease;
}

.space-node.collapsed .space-chevron {
  transform: rotate(-90deg);
}

.space-box {
  width: 20px;
  height: 20px;
  color: var(--text-primary);
  display: grid;
  place-items: center;
  flex-shrink: 0;
  transition: color 120ms ease;
}

.space-node.collapsed .space-box {
  color: var(--text-secondary);
}

.space-header:hover .space-box,
.space-header:hover .space-chevron {
  color: var(--text-primary);
}

.space-title {
  font-size: 13.5px;
  font-weight: 600;
  color: var(--text-primary);
  min-width: 0;
}

.space-title-input {
  height: 26px;
  min-width: 100px;
  max-width: 240px;
  flex: 1;
  padding: 0 8px;
  border: 1px solid var(--accent-primary);
  border-radius: 6px;
  background: var(--bg-app);
  color: var(--text-primary);
  font-size: 13px;
  font-weight: 600;
  outline: none;
  box-shadow: 0 0 0 2px var(--accent-soft);
}

.space-meta-inline {
  font-size: 11.5px;
  color: var(--text-secondary);
  font-variant-numeric: tabular-nums;
  white-space: nowrap;
  flex-shrink: 0;
}

.space-header-actions {
  display: inline-flex;
  align-items: center;
  gap: 2px;
  flex-shrink: 0;
}

.space-header-actions button {
  opacity: 0.68;
  transition:
    opacity 120ms ease,
    background-color 120ms ease,
    color 120ms ease;
}

.space-header:hover .space-header-actions button,
.space-header:focus-within .space-header-actions button,
.space-header-actions button:focus-visible {
  opacity: 1;
}

.space-add-btn,
.space-gear {
  width: 26px;
  height: 26px;
  border: 0;
  background: transparent;
  color: var(--text-secondary);
  border-radius: 6px;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  cursor: pointer;
}

.space-add-btn:hover,
.space-gear:hover {
  background: var(--bg-app);
  color: var(--text-primary);
}

.space-children {
  padding: 6px;
  display: flex;
  flex-direction: column;
  gap: 2px;
}

.space-children--grid {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(240px, 1fr));
  gap: 14px;
  padding: 12px 14px 16px;
}

.space-node.collapsed .space-children,
.space-node.collapsed .space-children--grid {
  display: none;
}

.space-node.collapsed .space-header {
  border-bottom: 0;
}

.space-doc-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
  padding: 8px 10px;
  border-radius: 6px;
  font-size: 13px;
  color: var(--text-primary);
  cursor: pointer;
}

.space-doc-row:hover {
  background: var(--bg-surface);
}

.space-doc-row:focus-visible {
  outline: 2px solid var(--accent-primary);
  outline-offset: -2px;
}

.space-doc-right {
  display: inline-flex;
  align-items: center;
  gap: 10px;
  flex-shrink: 0;
}

.table-wrap {
  border: 1px solid var(--border-default);
  border-radius: 12px;
  overflow-x: auto;
  background: var(--bg-app);
  box-shadow: 0 1px 2px rgba(9, 9, 11, 0.03);
}

table {
  width: 100%;
  border-collapse: collapse;
  font-size: 13px;
}

th {
  text-align: left;
  font-size: 11.5px;
  font-weight: 500;
  color: var(--text-secondary);
  background: var(--bg-surface);
  padding: 10px 16px;
  border-bottom: 1px solid var(--border-default);
}

td {
  padding: 12px 16px;
  border-bottom: 1px solid var(--bg-canvas);
  color: var(--text-primary);
  vertical-align: middle;
  white-space: nowrap;
}

tbody tr:last-child td {
  border-bottom: 0;
}

tbody tr {
  cursor: pointer;
  transition: background-color 120ms ease;
}

tbody tr:hover {
  background: var(--bg-surface);
}

tbody tr:focus-visible {
  outline: 2px solid var(--accent-primary);
  outline-offset: -2px;
}

.file-cell {
  display: flex;
  align-items: center;
  gap: 8px;
  min-width: 0;
}

.file-icon {
  width: 20px;
  height: 20px;
  color: var(--text-secondary);
  display: grid;
  place-items: center;
  flex-shrink: 0;
  transition: color 120ms ease;
}

.space-doc-row:hover .file-icon,
tbody tr:hover .file-icon,
.board-card:hover .file-icon {
  color: var(--text-primary);
}

.file-name {
  font-weight: 500;
  letter-spacing: -0.01em;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.space-tag {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  color: var(--text-secondary);
  font-size: 12.5px;
}

.role-badge {
  display: inline-flex;
  align-items: center;
  padding: 2px 8px;
  border-radius: 999px;
  font-size: 11.5px;
  font-weight: 500;
  border: 1px solid var(--border-default);
  background: var(--bg-canvas);
  color: var(--text-secondary);
}

.role-badge.edit {
  background: var(--accent-soft);
  border-color: color-mix(in srgb, var(--accent-primary) 28%, transparent);
  color: var(--accent-primary);
}

.peer {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  font-size: 12.5px;
  color: var(--text-secondary);
  font-variant-numeric: tabular-nums;
}

.peer.live {
  color: var(--success);
  font-weight: 500;
}

.peer-dot {
  width: 7px;
  height: 7px;
  border-radius: 999px;
  background: var(--border-strong);
}

.peer.live .peer-dot {
  width: 6px;
  height: 6px;
  background: var(--success);
}

.updated-cell {
  color: var(--text-secondary);
  font-size: 12.5px;
  font-variant-numeric: tabular-nums;
}

.action-col {
  width: 48px;
  text-align: right;
  padding-right: 12px;
}

.card-foot-right {
  display: inline-flex;
  align-items: center;
  gap: 8px;
}

.delete-btn {
  width: 26px;
  height: 26px;
  padding: 0;
  border: 0;
  border-radius: 6px;
  background: transparent;
  color: var(--text-secondary);
  display: inline-flex;
  align-items: center;
  justify-content: center;
  cursor: pointer;
  transition:
    background-color 120ms ease,
    color 120ms ease;
}

.delete-btn:hover {
  background: var(--danger-soft);
  color: var(--danger);
}

.grid-view {
  display: grid;
  grid-template-columns: repeat(3, minmax(0, 1fr));
  gap: 14px;
}

.board-card {
  border: 1px solid var(--border-default);
  border-radius: 12px;
  background: var(--bg-app);
  overflow: hidden;
  cursor: pointer;
  transition:
    border-color 140ms ease,
    transform 140ms ease,
    box-shadow 140ms ease;
}

.board-card:hover {
  border-color: var(--border-strong);
  transform: translateY(-1px);
  box-shadow: 0 8px 20px -12px rgba(9, 9, 11, 0.14);
}

.board-preview {
  height: 112px;
  background:
    radial-gradient(circle at 1px 1px, var(--canvas-grid) 1px, transparent 0),
    linear-gradient(180deg, var(--bg-surface) 0%, var(--bg-canvas) 100%);
  background-size:
    16px 16px,
    100% 100%;
  border-bottom: 1px solid var(--border-default);
  padding: 14px;
  display: flex;
  align-items: center;
  justify-content: center;
}

.wire-mock {
  width: 100%;
  height: 100%;
  border-radius: 6px;
  background: var(--bg-app);
  border: 1px solid var(--border-default);
  padding: 8px 10px;
  display: flex;
  flex-direction: column;
  gap: 6px;
}

.wire-bar {
  height: 6px;
  width: 46%;
  border-radius: 999px;
  background: var(--border-default);
}

.wire-cols {
  display: grid;
  grid-template-columns: 1.4fr 1fr;
  gap: 6px;
  flex: 1;
}

.wire-box {
  border-radius: 4px;
  background: var(--bg-canvas);
  border: 1px dashed var(--border-strong);
}

.board-body {
  padding: 12px 14px;
  display: flex;
  flex-direction: column;
  gap: 8px;
}

.board-top {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
}

.board-foot {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  font-size: 12px;
  color: var(--text-secondary);
}

.empty-state {
  border: 1px solid var(--border-default);
  border-radius: 12px;
  padding: 56px 24px;
  text-align: center;
  background: linear-gradient(180deg, var(--bg-app) 0%, var(--bg-surface) 100%);
}

.empty-title {
  font-size: 13.5px;
  font-weight: 600;
  letter-spacing: -0.01em;
  color: var(--text-primary);
}

.empty-desc {
  margin-top: 4px;
  font-size: 12.5px;
  color: var(--text-secondary);
}

@media (max-width: 900px) {
  .space-grid,
  .grid-view {
    grid-template-columns: 1fr;
  }
}
</style>
