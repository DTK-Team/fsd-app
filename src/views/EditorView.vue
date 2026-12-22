<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from "vue";
import { toast } from "vue-sonner";
import type { BoardMeta, ShapeKind } from "@drawteam/contract";
import type { BackendAdapter } from "../adapters/backendAdapter";
import CanvasStage from "../components/canvas/CanvasStage.vue";
import AppTopbar from "../components/layout/AppTopbar.vue";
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

const canvas = ref<InstanceType<typeof CanvasStage> | null>(null);
const leftCollapsed = ref(false);
const rightCollapsed = ref(false);
const canEdit = ref(true);
const selectedIds = ref<string[]>([]);

const showCreateModal = ref(false);

const scale = computed(() => canvas.value?.scale ?? 1);
const gridVisible = computed(() => canvas.value?.gridVisible ?? true);

watch(
  () => props.board.id,
  () => {
    selectedIds.value = [];
  }
);

function handleAddShape(kind: ShapeKind) {
  canvas.value?.createShapeAt(kind);
}

function handleToggleGrid() {
  if (!canvas.value) return;
  canvas.value.gridVisible = !canvas.value.gridVisible;
}

function handleSave() {
  if (!canEdit.value) {
    toast.warning("Bạn chỉ có quyền xem trong phòng này.");
    return;
  }
  // TODO(DRA-10): gọi Tauri IPC lưu tệp .fsd thật khi DRA-10 hoàn tất.
  toast.info("Tính năng lưu tệp .fsd đang được tích hợp (DRA-10).");
}

function openCreateModal() {
  showCreateModal.value = true;
}

function handleCreateNewBoard() {
  // TODO(DRA-10): kết nối Tauri IPC tạo tệp .fsd thật khi DRA-10 hoàn tất.
  showCreateModal.value = false;
  toast.info("Tính năng tạo tệp .fsd mới đang được tích hợp (DRA-10).");
}

function handleOpenFile() {
  // TODO(DRA-10): kết nối hộp thoại mở tệp .fsd ZIP thật.
  toast.info("Tính năng mở tệp .fsd từ ổ đĩa đang được tích hợp (DRA-10).");
}

function handleShare() {
  // TODO(DRA-8): kết nối chia sẻ phòng P2P / joinCode.
  toast.info("Tính năng chia sẻ Team Space (P2P joinCode) đang được tích hợp (DRA-8 / DRA-13).");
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
});

onBeforeUnmount(() => {
  window.removeEventListener("keydown", onKeyDown);
});
</script>

<template>
  <div class="flex h-screen flex-col overflow-hidden bg-[var(--bg-app)] text-[var(--text-primary)]">
    <AppTopbar
      :board-title="board.title"
      :scale="scale"
      :left-collapsed="leftCollapsed"
      :right-collapsed="rightCollapsed"
      :can-edit="canEdit"
      @go-home="emit('go-home')"
      @toggle-left="leftCollapsed = !leftCollapsed"
      @toggle-right="rightCollapsed = !rightCollapsed"
      @toggle-can-edit="canEdit = !canEdit"
      @create-new="openCreateModal"
      @open-file="handleOpenFile"
      @save="handleSave"
      @share="handleShare"
      @export="handleExport"
      @zoom-out="canvas?.zoomOut()"
      @zoom-in="canvas?.zoomIn()"
      @reset-view="canvas?.resetView()"
    />

    <div class="flex min-h-0 flex-1 overflow-hidden">
      <LeftSidebar :collapsed="leftCollapsed" :can-edit="canEdit" @add-shape="handleAddShape" />

      <main class="min-w-0 flex-1 overflow-hidden bg-[var(--bg-canvas)]">
        <CanvasStage
          ref="canvas"
          :key="board.id"
          :adapter="adapter"
          :board-id="board.id"
          :can-edit="canEdit"
          @selection-change="selectedIds = $event"
        />
      </main>

      <RightSidebar
        :board="board"
        :collapsed="rightCollapsed"
        :selected-count="selectedIds.length"
        :grid-visible="gridVisible"
        @toggle-grid="handleToggleGrid"
      >
        <PropertiesPanel
          :adapter="adapter"
          :board-id="board.id"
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
