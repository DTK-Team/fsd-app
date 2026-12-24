<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from "vue";
import { toast } from "vue-sonner";
import type { BoardMeta, EphemeralPayload, ShapeKind } from "@drawteam/contract";
import type { BackendAdapter } from "../adapters/backendAdapter";
import {
  formatFsdErrorMessage,
  notifyMissingAssets,
  resolveAccessRoleLabel,
} from "../lib/fsdArchiveUi";
import CanvasStage from "../components/canvas/CanvasStage.vue";
import AppTopbar, { type EditorDocTab } from "../components/layout/AppTopbar.vue";
import LeftSidebar from "../components/layout/LeftSidebar.vue";
import RightSidebar from "../components/layout/RightSidebar.vue";
import PropertiesPanel from "../components/inspector/PropertiesPanel.vue";
import CreateBoardDialog from "../components/dialogs/CreateBoardDialog.vue";

const props = defineProps<{
  adapter: BackendAdapter;
  board: BoardMeta;
}>();

const emit = defineEmits<{
  (e: "go-home"): void;
}>();

function formatDocTitle(title: string): string {
  const trimmed = title.trim() || "Untitled";
  return /\.fsd$/i.test(trimmed) ? trimmed : `${trimmed}.fsd`;
}

const canvas = ref<InstanceType<typeof CanvasStage> | null>(null);
const leftCollapsed = ref(false);
const rightCollapsed = ref(false);
const canEdit = ref(true);
const exportingArchive = ref(false);
const selectedIds = ref<string[]>([]);
const remoteCursors = ref<Record<string, EphemeralPayload>>({});
let unsubscribeEphemeral: (() => void) | null = null;
let lastCursorSentAt = 0;
const CURSOR_THROTTLE_MS = 50;

const tabs = ref<EditorDocTab[]>([
  { id: props.board.id, title: formatDocTitle(props.board.title), dirty: false },
]);
const activeTabId = ref(props.board.id);

const activeTab = computed(
  () => tabs.value.find((t) => t.id === activeTabId.value) ?? tabs.value[0]
);
const activeBoardId = computed(() => activeTab.value?.id ?? props.board.id);
const activeBoardTitle = computed(
  () => activeTab.value?.title ?? formatDocTitle(props.board.title)
);

const showCreateModal = ref(false);
const gridVisible = computed(() => canvas.value?.gridVisible ?? true);

watch(
  () => props.board.id,
  (newId) => {
    selectedIds.value = [];
    const title = formatDocTitle(props.board.title);
    const existing = tabs.value.find((t) => t.id === newId);
    if (!existing) {
      tabs.value = [{ id: newId, title, dirty: false }, ...tabs.value];
    } else {
      existing.title = title;
    }
    activeTabId.value = newId;
  }
);

function handleAddShape(kind: ShapeKind) {
  if (!canEdit.value) {
    toast.warning("Bạn chỉ có quyền xem trong phòng này.");
    return;
  }
  canvas.value?.createShapeAt(kind);
  if (activeTab.value) activeTab.value.dirty = true;
}

function handleToggleGrid() {
  if (!canvas.value) return;
  canvas.value.gridVisible = !canvas.value.gridVisible;
}

async function handleSave() {
  if (!canEdit.value) {
    toast.warning("Bạn chỉ có quyền xem trong phòng này.");
    return;
  }
  if (!props.adapter.exportFsdArchive) {
    toast.info("Adapter hiện tại chưa hỗ trợ xuất tệp .fsd.");
    return;
  }
  if (exportingArchive.value) return;
  exportingArchive.value = true;
  try {
    const destPath = `${activeBoardId.value}.fsd`;
    await props.adapter.exportFsdArchive(activeBoardId.value, destPath);
    if (activeTab.value) activeTab.value.dirty = false;
    toast.success(`Đã xuất ${destPath}`);
  } catch (err: unknown) {
    toast.error(formatFsdErrorMessage(err, "Không thể xuất tệp .fsd."));
  } finally {
    exportingArchive.value = false;
  }
}

async function syncBoardAccessOnOpen(boardId: string): Promise<void> {
  if (!props.adapter.openFsdArchive) return;
  try {
    const result = await props.adapter.openFsdArchive(`${boardId}.fsd`);
    const resolved = resolveAccessRoleLabel(result.role);
    canEdit.value = resolved.canEdit;
    notifyMissingAssets(result.missingAssets, (msg) => toast.warning(msg));
  } catch {
    canEdit.value = true;
  }
}

function handleSelectTab(tabId: string) {
  if (tabId === activeTabId.value) return;
  activeTabId.value = tabId;
  selectedIds.value = [];
}

function handleCloseTab(tabId: string) {
  const idx = tabs.value.findIndex((t) => t.id === tabId);
  if (idx === -1) return;
  const remaining = tabs.value.filter((t) => t.id !== tabId);
  if (remaining.length === 0) {
    emit("go-home");
    return;
  }
  tabs.value = remaining;
  if (activeTabId.value === tabId) {
    const next = remaining[Math.min(idx, remaining.length - 1)];
    activeTabId.value = next.id;
    selectedIds.value = [];
  }
}

function handleNewTab() {
  if (!canEdit.value) return;
  const existingNames = new Set(tabs.value.map((t) => t.title.toLowerCase()));
  let title = "Untitled.fsd";
  let n = 2;
  while (existingNames.has(title.toLowerCase())) {
    title = `Untitled-${n}.fsd`;
    n += 1;
  }
  const id = `tab-${Date.now()}-${Math.random().toString(36).slice(2, 6)}`;
  tabs.value = [...tabs.value, { id, title, dirty: false }];
  activeTabId.value = id;
  selectedIds.value = [];
}

function handleCreateNewBoard() {
  // TODO(DRA-10): kết nối Tauri IPC tạo tệp .fsd thật khi DRA-10 hoàn tất.
  showCreateModal.value = false;
  toast.info("Tính năng tạo tệp .fsd mới đang được tích hợp (DRA-10).");
}

async function handleShare() {
  if (!props.adapter.createRoomInvite) {
    toast.info("Adapter hiện tại chưa hỗ trợ chia sẻ phòng P2P (DRA-8).");
    return;
  }
  try {
    const joinCode = await props.adapter.createRoomInvite(activeBoardId.value);
    await navigator.clipboard?.writeText(joinCode).catch(() => undefined);
    toast.success(`Đã tạo joinCode phòng: ${joinCode}`);
  } catch (err: unknown) {
    toast.error(formatFsdErrorMessage(err, "Không thể tạo mã mời P2P."));
  }
}

async function bindEphemeralCursors(boardId: string): Promise<void> {
  unsubscribeEphemeral?.();
  unsubscribeEphemeral = null;
  remoteCursors.value = {};
  unsubscribeEphemeral = await props.adapter.subscribeEphemeral(boardId, (payload) => {
    if (!payload.cursor) return;
    remoteCursors.value = {
      ...remoteCursors.value,
      [payload.peerId]: payload,
    };
  });
}

function handlePointerMove(e: PointerEvent): void {
  if (!props.adapter.publishCursor) return;
  const now = performance.now();
  if (now - lastCursorSentAt < CURSOR_THROTTLE_MS) return;
  lastCursorSentAt = now;
  const payload: EphemeralPayload = {
    peerId: "local",
    peerName: "You",
    cursor: { x: e.clientX, y: e.clientY },
    selectedIds: selectedIds.value,
    draggingGhost: null,
  };
  void props.adapter.publishCursor(activeBoardId.value, payload);
}

function handleExport() {
  // TODO(DRA-19): kết nối hộp thoại xuất PDF / PNG.
  toast.info("Tính năng xuất PDF / PNG đang được tích hợp (DRA-19).");
}

function onKeyDown(e: KeyboardEvent) {
  const isMod = e.ctrlKey || e.metaKey;
  if (isMod && e.key.toLowerCase() === "s") {
    e.preventDefault();
    void handleSave();
  }
}

onMounted(() => {
  window.addEventListener("keydown", onKeyDown);
  void syncBoardAccessOnOpen(props.board.id);
  void bindEphemeralCursors(props.board.id);
});

onBeforeUnmount(() => {
  window.removeEventListener("keydown", onKeyDown);
  unsubscribeEphemeral?.();
  unsubscribeEphemeral = null;
});
</script>

<template>
  <div class="flex h-screen flex-col overflow-hidden bg-[var(--bg-app)] text-[var(--text-primary)]">
    <AppTopbar
      :tabs="tabs"
      :active-tab-id="activeTabId"
      :left-collapsed="leftCollapsed"
      :right-collapsed="rightCollapsed"
      :can-edit="canEdit"
      @go-home="emit('go-home')"
      @toggle-left="leftCollapsed = !leftCollapsed"
      @toggle-right="rightCollapsed = !rightCollapsed"
      @select-tab="handleSelectTab"
      @close-tab="handleCloseTab"
      @new-tab="handleNewTab"
      @share="handleShare"
      @export="handleExport"
    />

    <div class="flex min-h-0 flex-1 overflow-hidden">
      <LeftSidebar :collapsed="leftCollapsed" :can-edit="canEdit" @add-shape="handleAddShape" />

      <main
        class="min-w-0 flex-1 overflow-hidden bg-[var(--bg-canvas)]"
        @pointermove="handlePointerMove"
      >
        <CanvasStage
          ref="canvas"
          :key="activeBoardId"
          :adapter="adapter"
          :board-id="activeBoardId"
          :can-edit="canEdit"
          @selection-change="selectedIds = $event"
        />
      </main>

      <RightSidebar
        :board="{ ...board, id: activeBoardId, title: activeBoardTitle.replace(/\.fsd$/i, '') }"
        :collapsed="rightCollapsed"
        :selected-count="selectedIds.length"
        :grid-visible="gridVisible"
        @toggle-grid="handleToggleGrid"
      >
        <PropertiesPanel
          :adapter="adapter"
          :board-id="activeBoardId"
          :selected-ids="selectedIds"
          :can-edit="canEdit"
        />
      </RightSidebar>
    </div>

    <CreateBoardDialog
      :open="showCreateModal"
      placeholder="Ví dụ: Màn hình thanh toán"
      @close="showCreateModal = false"
      @submit="handleCreateNewBoard"
    />
  </div>
</template>
