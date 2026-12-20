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
import { isPersistedMockAdapter } from "../lib/canvas/persistedMockAdapter";

const props = defineProps<{
  adapter: BackendAdapter;
  board: BoardMeta;
}>();

const emit = defineEmits<{
  (e: "go-home"): void;
  (e: "open-board", board: BoardMeta): void;
  (e: "board-updated", board: BoardMeta): void;
}>();

const canvas = ref<InstanceType<typeof CanvasStage> | null>(null);
const leftCollapsed = ref(false);
const rightCollapsed = ref(false);
const canEdit = ref(true);
const selectedIds = ref<string[]>([]);
const saving = ref(false);

const showCreateModal = ref(false);
const createError = ref<string | null>(null);
const creating = ref(false);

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

async function handleSave() {
  if (saving.value) return;
  if (!canEdit.value) {
    toast.warning("Bạn chỉ có quyền xem trong phòng này.");
    return;
  }
  if (!isPersistedMockAdapter(props.adapter)) {
    // TODO(DRA-10): gọi Tauri IPC lưu tệp .fsd thật khi DRA-10 hoàn tất.
    toast.info("Tính năng lưu tệp .fsd trên Tauri đang được tích hợp (DRA-10).");
    return;
  }
  saving.value = true;
  try {
    const updated = await props.adapter.saveBoard(props.board.id);
    emit("board-updated", updated);
    toast.success("Lưu trang thành công!");
  } catch (err: unknown) {
    console.error("[EditorView] Lưu trang thất bại:", err);
    toast.error("Không thể lưu trang. Kiểm tra dung lượng hoặc quyền ghi.");
  } finally {
    saving.value = false;
  }
}

function openCreateModal() {
  createError.value = null;
  showCreateModal.value = true;
}

async function handleCreateNewBoard(title: string) {
  if (!isPersistedMockAdapter(props.adapter)) {
    // TODO(DRA-10): kết nối Tauri IPC tạo tệp .fsd thật.
    toast.info("Tạo tệp .fsd trên Tauri đang được tích hợp (DRA-10).");
    return;
  }
  creating.value = true;
  createError.value = null;
  try {
    const created = await props.adapter.createBoard(title);
    showCreateModal.value = false;
    toast.success("Đã tạo trang mới.");
    emit("open-board", created);
  } catch (createErr: unknown) {
    createError.value = createErr instanceof Error ? createErr.message : "Không thể tạo trang mới.";
  } finally {
    creating.value = false;
  }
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
      :saving="saving"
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
      :submitting="creating"
      :external-error="createError"
      placeholder="Ví dụ: Màn hình thanh toán"
      @close="showCreateModal = false"
      @submit="handleCreateNewBoard"
    />
  </div>
</template>
