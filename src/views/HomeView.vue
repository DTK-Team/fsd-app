<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref } from "vue";
import { toast } from "vue-sonner";
import type { BoardMeta } from "@drawteam/contract";
import type { BackendAdapter } from "../adapters/backendAdapter";
import {
  useBoards,
  type SpaceKind,
  type WorkspaceBoardItem,
  type WorkspaceFilter,
} from "../composables/useBoards";
import BoardListSection from "../components/workspace/BoardListSection.vue";
import JoinRoomModal from "../components/workspace/JoinRoomModal.vue";
import SpaceAccessModal from "../components/workspace/SpaceAccessModal.vue";
import WorkspaceHeader from "../components/workspace/WorkspaceHeader.vue";

import { BOARD_TABS_STORAGE_KEY } from "../lib/workspace/boardTabs";

const WORKSPACE_TITLES: Record<WorkspaceFilter, string> = {
  all: "Tất cả trang",
  solo: "Solo (Local)",
  team: "Team Space",
};

const props = defineProps<{ adapter: BackendAdapter }>();
const emit = defineEmits<{ (e: "open-board", board: BoardMeta, tabId?: string): void }>();

const {
  items,
  filteredItems,
  groupedTeamItems,
  livePeersCount,
  roomMembers,
  loading,
  error,
  activeFilter,
  activeView,
  searchQuery,
  loadBoards,
  createBoardItem,
  renameBoardItem,
  deleteBoardItem,
  createTabInBoard,
  deleteTabInBoard,
  joinRoomWithBackend,
  updateMemberRole,
  kickMember,
} = useBoards(props.adapter);

const headerRef = ref<{ focusSearch: () => void } | null>(null);
const creatingBoard = ref(false);
const deletingBoard = ref(false);
const joiningRoom = ref(false);
const joinError = ref<string | null>(null);
const pendingDelete = ref<WorkspaceBoardItem | null>(null);
const modalJoinOpen = ref(false);
const modalAccessOpen = ref(false);
const activeAccessSpace = ref("Team Space");

const workspaceTitle = computed(() => WORKSPACE_TITLES[activeFilter.value]);

const workspaceMeta = computed(() => {
  const peerLabel =
    livePeersCount.value > 0 ? `${livePeersCount.value} peer đang hoạt động` : "Chỉ lưu trên máy";
  if (activeFilter.value === "team") {
    const totalTabs = filteredItems.value.reduce((sum, item) => sum + item.tabs.length, 0);
    return `${filteredItems.value.length} tệp · ${totalTabs} tab · ${peerLabel}`;
  }
  return `${filteredItems.value.length} tệp · ${peerLabel}`;
});

const filterCounts = computed<Record<WorkspaceFilter, number>>(() => ({
  all: items.value.length,
  solo: items.value.filter((i) => i.space === "solo").length,
  team: items.value.filter((i) => i.space === "team").length,
}));

const teamGroups = computed(() => Object.entries(groupedTeamItems.value));

function buildUntitledName(): string {
  const existing = new Set(items.value.map((item) => item.name.toLowerCase()));
  if (!existing.has("untitled.fsd")) return "Untitled.fsd";
  let index = 2;
  while (existing.has(`untitled-${index}.fsd`)) index += 1;
  return `Untitled-${index}.fsd`;
}

async function handleQuickCreate(space: SpaceKind, spaceLabel?: string): Promise<void> {
  if (creatingBoard.value) return;
  creatingBoard.value = true;
  try {
    const created = createBoardItem(buildUntitledName(), space, spaceLabel);
    if (!created.ok) {
      toast.error(created.message);
      return;
    }
    let metaToOpen = created.item.meta;
    if (props.adapter.createBoard) {
      const snapshot = await props.adapter.createBoard(created.item.meta);
      metaToOpen = snapshot.meta;
    }
    toast.success(`Đã tạo ${created.item.name}`);
    emit("open-board", metaToOpen, metaToOpen.id);
  } catch (err: unknown) {
    toast.error(err instanceof Error ? err.message : "Không thể tạo board.");
    await loadBoards();
  } finally {
    creatingBoard.value = false;
  }
}

async function handleOpenBoard(item: WorkspaceBoardItem, tabId?: string): Promise<void> {
  try {
    let metaToOpen = item.meta;
    if (props.adapter.createBoard) {
      const snapshot = await props.adapter.createBoard(item.meta);
      metaToOpen = snapshot.meta;
    }
    emit("open-board", metaToOpen, tabId ?? item.tabs[0]?.id ?? metaToOpen.id);
  } catch (err: unknown) {
    toast.error(err instanceof Error ? err.message : "Không thể mở board.");
  }
}

async function handleRenameBoard(item: WorkspaceBoardItem, nextTitle: string): Promise<void> {
  const result = await renameBoardItem(item.id, nextTitle);
  if (!result.ok) {
    toast.error(result.message);
    return;
  }
  toast.success(`Đã đổi tên thành ${result.item.name.replace(/\.fsd$/i, "")}`);
}

async function handleCreateTeamTab(item: WorkspaceBoardItem): Promise<void> {
  try {
    if (props.adapter.createBoard) {
      await props.adapter.createBoard(item.meta);
    }
    const createdTab = await createTabInBoard(item.id);
    if (!createdTab) return;
    toast.success(`Đã thêm ${createdTab.title} vào ${item.name.replace(/\.fsd$/i, "")}`);
    emit("open-board", item.meta, createdTab.id);
  } catch (err: unknown) {
    toast.error(err instanceof Error ? err.message : "Không thể thêm tab mới.");
  }
}

async function handleDeleteTeamTab(item: WorkspaceBoardItem, tabId: string): Promise<void> {
  const target = item.tabs.find((t) => t.id === tabId);
  try {
    await deleteTabInBoard(item.id, tabId);
    if (target) {
      toast.success(`Đã xóa tab ${target.title}`);
    }
  } catch (err: unknown) {
    toast.error(err instanceof Error ? err.message : "Không thể xóa tab.");
  }
}

async function handleJoinSubmit(payload: {
  code: string;
  displayName: string;
  spaceName?: string;
  colorLabel: string;
}): Promise<void> {
  if (joiningRoom.value) return;
  joiningRoom.value = true;
  joinError.value = null;
  try {
    const result = await joinRoomWithBackend(payload.code, payload.displayName, payload.spaceName);
    if (!result.ok) {
      joinError.value = result.message;
      return;
    }
    modalJoinOpen.value = false;
    toast.success(
      `Đã tham gia ${result.item.name.replace(/\.fsd$/i, "")} (${payload.displayName} · ${result.item.role})`
    );
    emit("open-board", result.item.meta, result.item.tabs[0]?.id ?? result.item.meta.id);
  } finally {
    joiningRoom.value = false;
  }
}

function openAccessModal(spaceName: string): void {
  activeAccessSpace.value = spaceName;
  modalAccessOpen.value = true;
}

function handleRoleChange(memberId: string, role: "edit" | "view"): void {
  const updated = updateMemberRole(memberId, role);
  if (updated) {
    toast.success(`Đã đổi quyền ${updated.name} → ${role === "edit" ? "Edit" : "View"}`);
  }
}

function handleKickMember(memberId: string): void {
  const removed = kickMember(memberId);
  if (removed) {
    toast.success(`Đã mời ${removed.name} ra khỏi phòng`);
  }
}

function requestDeleteBoard(item: WorkspaceBoardItem): void {
  pendingDelete.value = item;
}

async function confirmDeleteBoard(): Promise<void> {
  const target = pendingDelete.value;
  if (!target || deletingBoard.value) return;
  deletingBoard.value = true;
  try {
    await deleteBoardItem(target.id);
    toast.success(`Đã xóa ${target.name.replace(/\.fsd$/i, "")}`);
    pendingDelete.value = null;
  } catch (err: unknown) {
    toast.error(err instanceof Error ? err.message : "Không thể xóa board.");
  } finally {
    deletingBoard.value = false;
  }
}

function handleCloseRoom(): void {
  modalAccessOpen.value = false;
  toast.info(`Đã đóng phòng P2P của ${activeAccessSpace.value}`);
}

function handleKeydown(event: KeyboardEvent): void {
  if ((event.metaKey || event.ctrlKey) && event.key.toLowerCase() === "k") {
    event.preventDefault();
    headerRef.value?.focusSearch();
    return;
  }
  if (event.key === "Escape") {
    if (pendingDelete.value) pendingDelete.value = null;
    else if (modalAccessOpen.value) modalAccessOpen.value = false;
    else if (modalJoinOpen.value) modalJoinOpen.value = false;
  }
}

function handleStorageSync(event: StorageEvent): void {
  if (event.key === "fsd.workspace.sharedSpaces" || event.key === BOARD_TABS_STORAGE_KEY) {
    void loadBoards();
  }
}

onMounted(() => {
  window.addEventListener("keydown", handleKeydown);
  window.addEventListener("storage", handleStorageSync);
  void loadBoards();
});

onBeforeUnmount(() => {
  window.removeEventListener("keydown", handleKeydown);
  window.removeEventListener("storage", handleStorageSync);
});
</script>

<template>
  <div class="workspace-shell">
    <WorkspaceHeader
      ref="headerRef"
      :search-query="searchQuery"
      :creating-board="creatingBoard"
      :workspace-title="workspaceTitle"
      :workspace-meta="workspaceMeta"
      :active-filter="activeFilter"
      :active-view="activeView"
      :filter-counts="filterCounts"
      :workspace-titles="WORKSPACE_TITLES"
      @update:search-query="searchQuery = $event"
      @update:active-filter="activeFilter = $event"
      @update:active-view="activeView = $event"
      @open-join="modalJoinOpen = true"
      @create-solo="handleQuickCreate('solo')"
    />

    <main class="workspace-main">
      <div class="content">
        <BoardListSection
          :loading="loading"
          :error="error"
          :active-filter="activeFilter"
          :active-view="activeView"
          :filtered-items="filteredItems"
          :team-groups="teamGroups"
          @retry="loadBoards"
          @open-board="handleOpenBoard"
          @rename-board="handleRenameBoard"
          @delete-board="requestDeleteBoard"
          @create-team-tab="handleCreateTeamTab"
          @delete-team-tab="handleDeleteTeamTab"
          @open-access="openAccessModal"
        />
      </div>
    </main>

    <div v-if="pendingDelete" class="confirm-backdrop" @click.self="pendingDelete = null">
      <div
        class="confirm-card"
        role="alertdialog"
        aria-modal="true"
        aria-labelledby="delete-board-title"
      >
        <h2 id="delete-board-title" class="confirm-title">Xóa board?</h2>
        <p class="confirm-desc">
          Bạn có chắc muốn xóa
          <strong>{{ pendingDelete.name.replace(/\.fsd$/i, "") }}</strong> không? Thao tác này không
          thể hoàn tác.
        </p>
        <div class="confirm-actions">
          <button
            type="button"
            class="confirm-cancel"
            :disabled="deletingBoard"
            @click="pendingDelete = null"
          >
            Hủy
          </button>
          <button
            type="button"
            class="confirm-danger"
            :disabled="deletingBoard"
            @click="confirmDeleteBoard"
          >
            {{ deletingBoard ? "Đang xóa..." : "Xóa" }}
          </button>
        </div>
      </div>
    </div>

    <JoinRoomModal
      :open="modalJoinOpen"
      :joining="joiningRoom"
      :error="joinError"
      @close="modalJoinOpen = false"
      @clear-error="joinError = null"
      @submit="handleJoinSubmit"
    />

    <SpaceAccessModal
      :open="modalAccessOpen"
      :space-name="activeAccessSpace"
      :members="roomMembers"
      @close="modalAccessOpen = false"
      @role-change="handleRoleChange"
      @kick="handleKickMember"
      @close-room="handleCloseRoom"
    />
  </div>
</template>

<style scoped>
.workspace-shell {
  height: 100dvh;
  width: 100%;
  background: var(--bg-app);
  color: var(--text-primary);
  overflow: hidden;
  display: flex;
  flex-direction: column;
}

.workspace-main {
  flex: 1;
  min-width: 0;
  overflow: auto;
}

.content {
  flex: 1;
  padding: 18px 28px 24px;
  display: flex;
  flex-direction: column;
  gap: 18px;
}

.confirm-backdrop {
  position: fixed;
  inset: 0;
  z-index: 60;
  display: flex;
  align-items: center;
  justify-content: center;
  background: rgba(9, 9, 11, 0.28);
  padding: 16px;
}

.confirm-card {
  width: 380px;
  max-width: 100%;
  border: 1px solid var(--border-default);
  border-radius: 14px;
  background: var(--bg-elevated);
  color: var(--text-primary);
  box-shadow: 0 24px 60px rgba(9, 9, 11, 0.22);
  padding: 20px 22px;
}

.confirm-title {
  margin: 0;
  font-size: 16px;
  font-weight: 700;
}

.confirm-desc {
  margin: 8px 0 18px;
  font-size: 13.5px;
  color: var(--text-secondary);
  line-height: 1.5;
}

.confirm-actions {
  display: flex;
  justify-content: flex-end;
  gap: 8px;
}

.confirm-cancel,
.confirm-danger {
  height: 36px;
  padding: 0 16px;
  border-radius: 8px;
  font-size: 13px;
  font-weight: 600;
  cursor: pointer;
}

.confirm-cancel {
  border: 1px solid var(--border-default);
  background: var(--bg-app);
  color: var(--text-primary);
}

.confirm-danger {
  border: 0;
  background: var(--danger);
  color: #fff;
}

.confirm-cancel:disabled,
.confirm-danger:disabled {
  opacity: 0.6;
  cursor: not-allowed;
}
</style>
