<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref } from "vue";
import { toast } from "vue-sonner";
import type { BoardMeta } from "@drawteam/contract";
import type { BackendAdapter } from "../adapters/backendAdapter";
import { useBoards, type SpaceKind, type WorkspaceFilter } from "../composables/useBoards";
import { formatFsdErrorMessage, notifyMissingAssets } from "../lib/fsdArchiveUi";
import BoardListSection from "../components/workspace/BoardListSection.vue";
import JoinRoomModal from "../components/workspace/JoinRoomModal.vue";
import SpaceAccessModal from "../components/workspace/SpaceAccessModal.vue";
import WorkspaceHeader from "../components/workspace/WorkspaceHeader.vue";

const WORKSPACE_TITLES: Record<WorkspaceFilter, string> = {
  all: "Tất cả trang",
  solo: "Solo (Local)",
  team: "Team Space",
};

const props = defineProps<{ adapter: BackendAdapter }>();
const emit = defineEmits<{ (e: "open-board", board: BoardMeta): void }>();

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
  joinRoomItem,
  updateMemberRole,
  kickMember,
} = useBoards(props.adapter);

const headerRef = ref<{ focusSearch: () => void } | null>(null);
const creatingBoard = ref(false);
const importingArchive = ref(false);
const archiveInputRef = ref<HTMLInputElement | null>(null);
const modalJoinOpen = ref(false);
const modalAccessOpen = ref(false);
const activeAccessSpace = ref("Core");

const workspaceTitle = computed(() => WORKSPACE_TITLES[activeFilter.value]);

const workspaceMeta = computed(() => {
  const peerLabel =
    livePeersCount.value > 0 ? `${livePeersCount.value} peer đang hoạt động` : "Chỉ lưu trên máy";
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
    toast.success(
      space === "team"
        ? `Đã tạo ${created.item.name} trong ${created.item.spaceLabel}`
        : `Đã tạo ${created.item.name}`
    );
    emit("open-board", created.item.meta);
  } finally {
    creatingBoard.value = false;
  }
}

function handleJoinSubmit(payload: {
  code: string;
  displayName: string;
  colorLabel: string;
}): void {
  const created = joinRoomItem(payload.code, payload.displayName, payload.colorLabel);
  if (!created) {
    toast.error("Mã phòng không hợp lệ.");
    return;
  }
  modalJoinOpen.value = false;
  toast.success(
    `Đã tham gia ${created.spaceLabel} (${payload.displayName} · ${payload.colorLabel})`
  );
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

function triggerImportArchive(): void {
  if (importingArchive.value) return;
  archiveInputRef.value?.click();
}

async function handleArchiveFileChange(event: Event): Promise<void> {
  const input = event.target as HTMLInputElement | null;
  const file = input?.files?.[0];
  if (input) input.value = "";
  if (!file) return;

  const filePath = (file as File & { path?: string }).path || file.name;
  importingArchive.value = true;
  try {
    if (props.adapter.openFsdArchive) {
      const result = await props.adapter.openFsdArchive(filePath);
      const roleState = result.role === "can_view" ? "Can view" : "Can edit";
      notifyMissingAssets(result.missingAssets, (msg) => toast.warning(msg));
      toast.success(`Đã mở ${file.name} (${roleState})`);
      await loadBoards();
      emit("open-board", result.snapshot.meta);
      return;
    }
    toast.error("Adapter hiện tại chưa hỗ trợ mở tệp .fsd.");
  } catch (err: unknown) {
    toast.error(formatFsdErrorMessage(err, "Không thể mở tệp .fsd."));
  } finally {
    importingArchive.value = false;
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
    if (modalAccessOpen.value) modalAccessOpen.value = false;
    else if (modalJoinOpen.value) modalJoinOpen.value = false;
  }
}

onMounted(() => {
  window.addEventListener("keydown", handleKeydown);
  void loadBoards();
});

onBeforeUnmount(() => {
  window.removeEventListener("keydown", handleKeydown);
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

    <div class="px-6 pt-2 flex justify-end">
      <button
        type="button"
        class="text-xs underline"
        :disabled="importingArchive"
        @click="triggerImportArchive"
      >
        {{ importingArchive ? "Đang mở .fsd..." : "Mở tệp .fsd" }}
      </button>
    </div>

    <input
      ref="archiveInputRef"
      type="file"
      accept=".fsd"
      class="hidden"
      aria-label="Chọn tệp .fsd"
      @change="handleArchiveFileChange"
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
          @open-board="emit('open-board', $event.meta)"
          @create-team-board="handleQuickCreate('team', $event)"
          @open-access="openAccessModal"
        />
      </div>
    </main>

    <JoinRoomModal
      :open="modalJoinOpen"
      @close="modalJoinOpen = false"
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
  padding: 24px 28px;
  display: flex;
  flex-direction: column;
  gap: 18px;
}
</style>
