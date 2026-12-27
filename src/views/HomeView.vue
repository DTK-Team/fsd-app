<script setup lang="ts">
import { computed, defineAsyncComponent, onBeforeUnmount, onMounted, ref, watch } from "vue";
import { AlertTriangle, X } from "lucide-vue-next";
import type { BoardAccessRole, BoardMeta, StorageWarning } from "@fsd/contract";
import type {
  BackendAdapter,
  RoomPeerPresence,
  RoomShareState,
  Unsubscribe,
} from "../adapters/backendAdapter";
import { useBoards, type SpaceKind, type WorkspaceBoardItem } from "../composables/useBoards";
import BoardListSection from "../components/workspace/BoardListSection.vue";
import type { FolderAvatarItem } from "../components/workspace/FolderIllustration.vue";
import WorkspaceHeader from "../components/workspace/WorkspaceHeader.vue";

const ConfirmDeleteModal = defineAsyncComponent(
  () => import("../components/workspace/ConfirmDeleteModal.vue")
);
const JoinRoomModal = defineAsyncComponent(
  () => import("../components/workspace/JoinRoomModal.vue")
);
const SpaceAccessModal = defineAsyncComponent(
  () => import("../components/workspace/SpaceAccessModal.vue")
);

import { BOARD_TABS_STORAGE_KEY, getBoardTabs } from "../lib/workspace/boardTabs";
import { saveActiveSheet } from "../lib/canvas/sheets";
import { notify } from "../lib/notify";

const DISPLAY_NAME_KEY = "fsd.profile.displayName";
const AVATAR_COLORS = ["#18181b", "#047857", "#7c3aed", "#b45309", "#2563eb", "#db2777"] as const;

const props = defineProps<{ adapter: BackendAdapter }>();
const emit = defineEmits<{ (e: "open-board", board: BoardMeta, tabId?: string): void }>();

const {
  items,
  filteredItems,
  loading,
  error,
  activeFilter,
  activeView,
  searchQuery,
  loadBoards,
  createBoardItem,
  renameBoardItem,
  deleteBoardItem,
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

function initialsFrom(name: string): string {
  const cleaned = name.trim().replace(/[^a-zA-Z0-9\p{L}\s]/gu, "");
  const parts = cleaned.split(/\s+/).filter(Boolean);
  if (parts.length >= 2) {
    return `${parts[0][0]}${parts[parts.length - 1][0]}`.toUpperCase();
  }
  return cleaned.slice(0, 2).toUpperCase() || "LT";
}

const ownerInitials = computed(() => {
  try {
    const stored = localStorage.getItem(DISPLAY_NAME_KEY)?.trim();
    if (stored) return initialsFrom(stored);
  } catch {
    // Bỏ qua khi storage bị chặn.
  }
  return "LT";
});

const soloItems = computed(() => items.value.filter((i) => i.space === "solo"));
const teamItems = computed(() =>
  items.value.filter((i) => i.space === "team" && i.role !== "Kicked")
);

const soloCount = computed(() => soloItems.value.length);
const soloSheetsCount = computed(() =>
  soloItems.value.reduce((sum, item) => sum + item.tabs.length, 0)
);
const teamCount = computed(() => teamItems.value.length);
const teamSheetsCount = computed(() =>
  teamItems.value.reduce((sum, item) => sum + item.tabs.length, 0)
);

const teamAvatars = computed<FolderAvatarItem[]>(() => {
  const seen = new Set<string>();
  const result: FolderAvatarItem[] = [];
  for (const item of teamItems.value) {
    for (const peer of item.peers ?? []) {
      if (peer.role === "kicked") continue;
      const key = peer.peerId;
      if (seen.has(key)) continue;
      seen.add(key);
      const color =
        key === "local"
          ? "#18181b"
          : AVATAR_COLORS[1 + (result.length % (AVATAR_COLORS.length - 1))];
      result.push({ initials: initialsFrom(peer.displayName || peer.peerId), color });
      if (result.length >= 4) return result;
    }
  }
  if (result.length === 0) {
    result.push({ initials: ownerInitials.value, color: "#18181b" });
  }
  return result;
});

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
      notify.error("Không thể tạo tệp mới", { description: created.message });
      return;
    }
    let metaToOpen = created.item.meta;
    if (props.adapter.createBoard) {
      const snapshot = await props.adapter.createBoard(created.item.meta);
      metaToOpen = snapshot.meta;
    }
    if (space === "team") {
      markBoardShared(metaToOpen.id, metaToOpen.title, 0, true);
    }
    notify.success(`Đã tạo ${created.item.name}`, { id: "create-board" });
    emit("open-board", metaToOpen, metaToOpen.id);
  } catch (err: unknown) {
    notify.error("Không thể tạo tệp mới", {
      description: err instanceof Error ? err.message : "Vui lòng thử lại sau.",
    });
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
    if (tabId) {
      saveActiveSheet(metaToOpen.id, tabId);
    }
    emit("open-board", metaToOpen, tabId ?? item.tabs[0]?.id ?? metaToOpen.id);
  } catch (err: unknown) {
    notify.error("Không thể mở tệp", {
      description: err instanceof Error ? err.message : "Vui lòng thử lại sau.",
    });
  }
}

async function handleRenameBoard(item: WorkspaceBoardItem, nextTitle: string): Promise<void> {
  const result = await renameBoardItem(item.id, nextTitle);
  if (!result.ok) {
    notify.error("Không thể đổi tên tệp", { description: result.message });
    return;
  }
  notify.success("Đã đổi tên tệp", { id: "rename-board" });
}

async function handleJoinSubmit(payload: {
  code: string;
  displayName: string;
  spaceName?: string;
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
    notify.success(`Đã vào phòng ${result.item.name}`, { id: "join-room" });
    emit("open-board", result.item.meta, result.item.tabs[0]?.id ?? result.item.meta.id);
  } finally {
    joiningRoom.value = false;
  }
}

function warningBoardTitle(boardId: string): string {
  const matched = items.value.find((item) => item.id === boardId);
  return matched?.name ?? boardId;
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
    accessError.value = "Môi trường hiện tại chưa hỗ trợ chia sẻ phòng P2P.";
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
    const copied = await navigator.clipboard
      ?.writeText(joinCode)
      .then(() => true)
      .catch(() => false);
    notify.success(copied ? "Đã mở phòng và sao chép liên kết" : "Đã mở phòng chia sẻ", {
      id: "room-invite",
    });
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
  notify.info("Đã chuyển về không gian cá nhân");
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
    notify.success(
      role === "kicked"
        ? "Đã đuổi thành viên khỏi phòng"
        : role === "can_edit"
          ? "Đã cấp quyền chỉnh sửa"
          : "Đã chuyển sang chỉ xem",
      {
        id: "peer-role",
      }
    );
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

async function handleKickPeer(peerId: string): Promise<void> {
  const target = activeAccessItem.value;
  if (!target) return;
  if (!props.adapter.kickPeer) {
    accessError.value = "Môi trường hiện tại chưa hỗ trợ đuổi thành viên.";
    return;
  }
  accessUpdatingPeerId.value = peerId;
  accessError.value = null;
  try {
    const nextState = await props.adapter.kickPeer(target.id, peerId);
    if (activeAccessItem.value?.id === target.id) {
      applyAccessState(nextState);
    }
    notify.success("Đã đuổi thành viên khỏi phòng", { id: "peer-role" });
  } catch (err: unknown) {
    accessError.value =
      typeof err === "string"
        ? err
        : err instanceof Error
          ? err.message
          : "Không thể đuổi thành viên khỏi phòng.";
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
    pendingDelete.value = null;
    notify.success(`Đã xóa ${target.name}`, { id: "delete-board" });
  } catch (err: unknown) {
    notify.error("Không thể xóa tệp", {
      description: err instanceof Error ? err.message : "Vui lòng thử lại sau.",
    });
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
    closeAccessModal();
    notify.success("Đã dừng chia sẻ phòng", { id: "close-room" });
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
    if (event.defaultPrevented) return;
    if (pendingDelete.value) {
      if (!deletingBoard.value) pendingDelete.value = null;
    } else if (modalAccessOpen.value) closeAccessModal();
    else if (modalJoinOpen.value && !joiningRoom.value) modalJoinOpen.value = false;
  }
}

const roomSubscriptions = new Map<string, Unsubscribe>();
const pendingSubBoardIds = new Set<string>();
let isUnmounted = false;

function syncTeamRoomSubscriptions(): void {
  if (!props.adapter.subscribeRoomState || isUnmounted) return;
  const teamIds = new Set(
    items.value
      .filter((item) => item.space === "team" && item.role !== "Kicked")
      .map((item) => item.id)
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
        const stillTeam = items.value.some(
          (item) => item.id === boardId && item.space === "team" && item.role !== "Kicked"
        );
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
      .filter((item) => item.space === "team" && item.role !== "Kicked")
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
    <main class="workspace-main">
      <WorkspaceHeader
        ref="headerRef"
        class="shrink-0"
        :search-query="searchQuery"
        :creating-board="creatingBoard"
        :active-filter="activeFilter"
        :active-view="activeView"
        :solo-count="soloCount"
        :solo-sheets-count="soloSheetsCount"
        :team-count="teamCount"
        :team-sheets-count="teamSheetsCount"
        :team-avatars="teamAvatars"
        @update:search-query="searchQuery = $event"
        @update:active-filter="activeFilter = $event"
        @update:active-view="activeView = $event"
        @open-join="modalJoinOpen = true"
        @create-solo="handleQuickCreate('solo')"
        @create-team="handleQuickCreate('team')"
      />

      <div class="content">
        <div v-if="storageWarnings.length > 0" class="warning-stack" role="status">
          <div
            v-for="warning in storageWarnings"
            :key="`${warning.boardId}:${warning.kind}`"
            class="warning-banner"
          >
            <AlertTriangle class="warning-icon" />
            <div class="warning-body">
              <strong>{{ warningBoardTitle(warning.boardId) }}:</strong> {{ warning.message }}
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
          :owner-initials="ownerInitials"
          @retry="loadBoards"
          @open-board="handleOpenBoard"
          @rename-board="handleRenameBoard"
          @delete-board="requestDeleteBoard"
          @open-access="openAccessModal"
        />
      </div>
    </main>

    <ConfirmDeleteModal
      v-if="pendingDelete"
      :item="pendingDelete"
      :deleting="deletingBoard"
      @cancel="pendingDelete = null"
      @confirm="confirmDeleteBoard"
    />

    <JoinRoomModal
      v-if="modalJoinOpen"
      :open="modalJoinOpen"
      :joining="joiningRoom"
      :error="joinError"
      @close="modalJoinOpen = false"
      @clear-error="joinError = null"
      @submit="handleJoinSubmit"
    />

    <SpaceAccessModal
      v-if="modalAccessOpen"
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
      @kick-peer="handleKickPeer"
      @close-room="handleCloseRoom"
    />
  </div>
</template>

<style scoped>
.workspace-shell {
  height: 100%;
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
  min-height: 0;
  display: flex;
  flex-direction: column;
  overflow: hidden;
}

.content {
  flex: 1;
  min-height: 0;
  width: 100%;
  padding: 16px 40px 24px;
  display: flex;
  flex-direction: column;
  gap: 18px;
  overflow: hidden;
}

.warning-stack {
  display: flex;
  flex-direction: column;
  gap: 8px;
  flex-shrink: 0;
}

.warning-banner {
  display: flex;
  align-items: flex-start;
  gap: 10px;
  border: 1px solid color-mix(in srgb, var(--warning) 35%, transparent);
  background: var(--warning-soft);
  color: var(--warning-text);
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
  color: var(--warning-text);
  opacity: 0.9;
  font-size: 12px;
}

.warning-close {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 24px;
  height: 24px;
  flex-shrink: 0;
  border: none;
  background: transparent;
  color: var(--warning-text);
  cursor: pointer;
  border-radius: 6px;
}

.warning-close:hover {
  background: color-mix(in srgb, var(--warning) 16%, transparent);
}

.warning-close-icon {
  width: 15px;
  height: 15px;
}
</style>
