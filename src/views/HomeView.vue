<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from "vue";
import { AlertTriangle, X } from "lucide-vue-next";
import { toast } from "vue-sonner";
import type { BoardAccessRole, BoardMeta, StorageWarning } from "@drawteam/contract";
import type {
  BackendAdapter,
  RoomPeerPresence,
  RoomShareState,
  Unsubscribe,
} from "../adapters/backendAdapter";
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

import { BOARD_TABS_STORAGE_KEY, getBoardTabs } from "../lib/workspace/boardTabs";

const DISPLAY_NAME_KEY = "fsd.profile.displayName";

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
  markBoardShared,
  applyRoomShareUpdate,
  markBoardUnshared,
} = useBoards(props.adapter);

const headerRef = ref<{ focusSearch: () => void } | null>(null);
const creatingBoard = ref(false);
const deletingBoard = ref(false);
const joiningRoom = ref(false);
const joinError = ref<string | null>(null);
const pendingDelete = ref<WorkspaceBoardItem | null>(null);
const modalJoinOpen = ref(false);
const modalAccessOpen = ref(false);
const activeAccessItem = ref<WorkspaceBoardItem | null>(null);
const accessIsShared = ref(false);
const accessJoinCode = ref("");
const accessLocalRole = ref<BoardAccessRole>("can_edit");
const accessLocalIsOwner = ref(false);
const accessPeers = ref<RoomPeerPresence[]>([]);
const accessLoading = ref(false);
const accessCreating = ref(false);
const accessClosing = ref(false);
const accessUpdatingPeerId = ref<string | null>(null);
const accessError = ref<string | null>(null);
let unsubscribeAccessRoom: Unsubscribe | null = null;

const activeAccessSpace = computed(
  () => activeAccessItem.value?.name.replace(/\.fsd$/i, "") || "Team Space"
);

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

function applyAccessState(state: RoomShareState): void {
  const shared =
    state.isShared ?? (Boolean(state.joinCode) && !state.joinCode.startsWith("fsd-room:"));
  accessIsShared.value = shared;
  accessJoinCode.value = shared ? state.joinCode : "";
  accessLocalRole.value = state.role;
  accessLocalIsOwner.value = shared ? Boolean(state.isOwner) : true;
  accessPeers.value = shared ? state.peers : [];
}

function closeAccessModal(): void {
  modalAccessOpen.value = false;
  activeAccessItem.value = null;
  accessError.value = null;
  accessLoading.value = false;
  unsubscribeAccessRoom?.();
  unsubscribeAccessRoom = null;
}

async function openAccessModal(item: WorkspaceBoardItem): Promise<void> {
  unsubscribeAccessRoom?.();
  unsubscribeAccessRoom = null;
  activeAccessItem.value = item;
  accessIsShared.value = false;
  accessJoinCode.value = "";
  accessLocalRole.value = "can_edit";
  accessLocalIsOwner.value = false;
  accessPeers.value = [];
  accessError.value = null;
  accessLoading.value = true;
  modalAccessOpen.value = true;

  const boardId = item.id;
  try {
    if (props.adapter.getRoomShareState) {
      const state = await props.adapter.getRoomShareState(boardId);
      if (activeAccessItem.value?.id === boardId) {
        applyAccessState(state);
      }
    }
    if (props.adapter.subscribeRoomState) {
      const unsub = await props.adapter
        .subscribeRoomState(boardId, (state) => {
          if (activeAccessItem.value?.id === boardId) {
            applyAccessState(state);
          }
        })
        .catch(() => null);
      if (activeAccessItem.value?.id !== boardId) {
        unsub?.();
      } else {
        unsubscribeAccessRoom = unsub;
      }
    }
  } catch (err: unknown) {
    if (activeAccessItem.value?.id === boardId) {
      accessError.value =
        err instanceof Error ? err.message : "Không thể tải trạng thái phòng P2P.";
    }
  } finally {
    if (activeAccessItem.value?.id === boardId) {
      accessLoading.value = false;
    }
  }
}

async function handleCreateAccessRoom(): Promise<void> {
  const target = activeAccessItem.value;
  if (!target || accessCreating.value) return;
  if (!props.adapter.createRoomInvite) {
    accessError.value = "Adapter hiện tại chưa hỗ trợ tạo mã mời P2P.";
    return;
  }
  accessCreating.value = true;
  accessError.value = null;
  let displayName = "";
  try {
    displayName = localStorage.getItem(DISPLAY_NAME_KEY)?.trim() || "";
  } catch {
    displayName = "";
  }
  try {
    const joinCode = await props.adapter.createRoomInvite(
      target.id,
      displayName || undefined,
      getBoardTabs(target.id)
    );
    if (props.adapter.getRoomShareState) {
      const state = await props.adapter.getRoomShareState(target.id);
      if (activeAccessItem.value?.id === target.id) {
        applyAccessState(state);
      }
    } else if (activeAccessItem.value?.id === target.id) {
      accessIsShared.value = true;
      accessJoinCode.value = joinCode;
    }
    markBoardShared(
      target.id,
      target.name.replace(/\.fsd$/i, "").trim(),
      accessPeers.value.filter((p) => p.peerId !== "local" && p.online).length
    );
    await navigator.clipboard?.writeText(joinCode).catch(() => undefined);
    toast.success("Đã mở lại phòng P2P và sao chép mã mời.");
  } catch (err: unknown) {
    accessError.value =
      typeof err === "string"
        ? err
        : err instanceof Error
          ? err.message
          : "Không thể mở lại phòng P2P.";
  } finally {
    accessCreating.value = false;
  }
}

function handleMoveToSolo(): void {
  const target = activeAccessItem.value;
  if (!target) return;
  markBoardUnshared(target.id);
  closeAccessModal();
  toast.info(`Đã chuyển ${target.name.replace(/\.fsd$/i, "")} về Solo (Local).`);
}

async function handleRoleChange(peerId: string, role: BoardAccessRole): Promise<void> {
  const target = activeAccessItem.value;
  if (!target || !props.adapter.setPeerRole) return;
  accessUpdatingPeerId.value = peerId;
  accessError.value = null;
  try {
    const nextState = await props.adapter.setPeerRole(target.id, peerId, role);
    if (activeAccessItem.value?.id === target.id) {
      applyAccessState(nextState);
    }
    toast.success(`Đã cập nhật quyền thành ${role === "can_edit" ? "Chỉnh sửa" : "Chỉ xem"}.`);
  } catch (err: unknown) {
    accessError.value =
      typeof err === "string"
        ? err
        : err instanceof Error
          ? err.message
          : "Không thể cập nhật quyền thành viên.";
  } finally {
    accessUpdatingPeerId.value = null;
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

async function handleCloseRoom(): Promise<void> {
  const target = activeAccessItem.value;
  if (!target || accessClosing.value) return;
  accessClosing.value = true;
  accessError.value = null;
  try {
    if (props.adapter.closeRoom) {
      await props.adapter.closeRoom(target.id);
    }
    markBoardUnshared(target.id);
    const label = target.name.replace(/\.fsd$/i, "");
    closeAccessModal();
    toast.success(`Đã đóng phòng P2P của ${label}`);
  } catch (err: unknown) {
    accessError.value =
      typeof err === "string"
        ? err
        : err instanceof Error
          ? err.message
          : "Không thể đóng phòng P2P.";
  } finally {
    accessClosing.value = false;
  }
}

function handleKeydown(event: KeyboardEvent): void {
  if ((event.metaKey || event.ctrlKey) && event.key.toLowerCase() === "k") {
    event.preventDefault();
    headerRef.value?.focusSearch();
    return;
  }
  if (event.key === "Escape") {
    if (pendingDelete.value) pendingDelete.value = null;
    else if (modalAccessOpen.value) closeAccessModal();
    else if (modalJoinOpen.value) modalJoinOpen.value = false;
  }
}

const roomSubscriptions = new Map<string, Unsubscribe>();
const pendingSubBoardIds = new Set<string>();
let isUnmounted = false;

function syncTeamRoomSubscriptions(): void {
  if (!props.adapter.subscribeRoomState || isUnmounted) return;
  const teamIds = new Set(
    items.value.filter((item) => item.space === "team").map((item) => item.id)
  );

  for (const [boardId, unsub] of roomSubscriptions) {
    if (!teamIds.has(boardId)) {
      unsub();
      roomSubscriptions.delete(boardId);
    }
  }

  for (const boardId of teamIds) {
    if (roomSubscriptions.has(boardId) || pendingSubBoardIds.has(boardId)) continue;
    pendingSubBoardIds.add(boardId);
    void props.adapter
      .subscribeRoomState(boardId, (state) => {
        applyRoomShareUpdate(boardId, state);
      })
      .then((unsub) => {
        pendingSubBoardIds.delete(boardId);
        const stillTeam = items.value.some((item) => item.id === boardId && item.space === "team");
        if (isUnmounted || !stillTeam) {
          unsub();
          return;
        }
        roomSubscriptions.set(boardId, unsub);
      })
      .catch(() => {
        pendingSubBoardIds.delete(boardId);
      });
  }
}

watch(
  () =>
    items.value
      .filter((item) => item.space === "team")
      .map((item) => item.id)
      .sort()
      .join("\0"),
  () => {
    syncTeamRoomSubscriptions();
  },
  { immediate: true }
);

function handleStorageSync(event: StorageEvent): void {
  if (event.key === "fsd.workspace.sharedSpaces" || event.key === BOARD_TABS_STORAGE_KEY) {
    void loadBoards();
  }
}

const storageWarnings = ref<StorageWarning[]>([]);
let unsubscribeWarnings: Unsubscribe | null = null;

async function refreshStorageWarnings(): Promise<void> {
  if (!props.adapter.getStorageWarnings || isUnmounted) return;
  try {
    storageWarnings.value = await props.adapter.getStorageWarnings();
  } catch {
    // Không chặn tải danh sách bảng nếu không đọc được cảnh báo lưu trữ.
  }
}

async function handleDismissWarning(warning: StorageWarning): Promise<void> {
  storageWarnings.value = storageWarnings.value.filter(
    (w) => !(w.boardId === warning.boardId && w.kind === warning.kind)
  );
  if (props.adapter.dismissStorageWarning) {
    try {
      await props.adapter.dismissStorageWarning(warning.boardId, warning.kind);
    } catch {
      // Đã ẩn tạm trên UI.
    }
  }
}

onMounted(() => {
  window.addEventListener("keydown", handleKeydown);
  window.addEventListener("storage", handleStorageSync);
  void loadBoards().finally(() => {
    void refreshStorageWarnings();
  });
  if (props.adapter.subscribeStorageWarnings) {
    void props.adapter
      .subscribeStorageWarnings((warnings) => {
        storageWarnings.value = warnings;
      })
      .then((unsub) => {
        if (isUnmounted) {
          unsub();
          return;
        }
        unsubscribeWarnings = unsub;
      })
      .catch(() => {
        // Không chặn HomeView nếu không đăng ký được listener.
      });
  }
});

onBeforeUnmount(() => {
  isUnmounted = true;
  window.removeEventListener("keydown", handleKeydown);
  window.removeEventListener("storage", handleStorageSync);
  unsubscribeAccessRoom?.();
  unsubscribeAccessRoom = null;
  unsubscribeWarnings?.();
  unsubscribeWarnings = null;
  for (const unsub of roomSubscriptions.values()) {
    unsub();
  }
  roomSubscriptions.clear();
  pendingSubBoardIds.clear();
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
        <div v-if="storageWarnings.length > 0" class="warning-stack" role="status">
          <div
            v-for="warning in storageWarnings"
            :key="`${warning.boardId}:${warning.kind}`"
            class="warning-banner"
          >
            <AlertTriangle class="warning-icon" />
            <div class="warning-body">
              <strong>{{ warning.boardId }}:</strong> {{ warning.message }}
              <span v-if="warning.detail" class="warning-detail"> ({{ warning.detail }})</span>
            </div>
            <button
              type="button"
              class="warning-close"
              aria-label="Đóng cảnh báo"
              @click="handleDismissWarning(warning)"
            >
              <X class="warning-close-icon" />
            </button>
          </div>
        </div>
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
      :is-shared="accessIsShared"
      :join-code="accessJoinCode"
      :local-role="accessLocalRole"
      :local-is-owner="accessLocalIsOwner"
      :peers="accessPeers"
      :loading="accessLoading"
      :creating="accessCreating"
      :closing="accessClosing"
      :updating-peer-id="accessUpdatingPeerId"
      :error="accessError"
      @close="closeAccessModal"
      @create-room="handleCreateAccessRoom"
      @move-to-solo="handleMoveToSolo"
      @role-change="handleRoleChange"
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

.warning-stack {
  display: flex;
  flex-direction: column;
  gap: 8px;
}

.warning-banner {
  display: flex;
  align-items: flex-start;
  gap: 10px;
  border: 1px solid #f59e0b66;
  background: #fffbeb;
  color: #92400e;
  border-radius: 10px;
  padding: 10px 12px;
  font-size: 13px;
  line-height: 1.45;
}

.warning-icon {
  width: 16px;
  height: 16px;
  flex-shrink: 0;
  margin-top: 2px;
}

.warning-body {
  flex: 1;
  min-width: 0;
}

.warning-detail {
  color: #b45309;
  font-size: 12px;
}

.warning-close {
  border: none;
  background: transparent;
  color: #92400e;
  cursor: pointer;
  padding: 2px;
  border-radius: 6px;
}

.warning-close:hover {
  background: #fef3c7;
}

.warning-close-icon {
  width: 15px;
  height: 15px;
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
