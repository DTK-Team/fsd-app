<script setup lang="ts">
import { onBeforeUnmount, onMounted, ref } from "vue";
import { FileUp } from "lucide-vue-next";
import { CURRENT_SCHEMA_VERSION, type BoardMeta } from "@drawteam/contract";
import HomeView from "./views/HomeView.vue";
import EditorView from "./views/EditorView.vue";
import WebMenuBar from "./components/layout/WebMenuBar.vue";
import ShortcutsModal from "./components/dialogs/ShortcutsModal.vue";
import McpSettingsModal from "./components/dialogs/McpSettingsModal.vue";
import AppToaster from "./components/ui/AppToaster.vue";
import { PersistedMockAdapter } from "./lib/canvas/persistedMockAdapter";
import { TauriAdapter } from "./adapters/tauriAdapter";
import type {
  BackendAdapter,
  FileDropEvent,
  FileMenuAction,
  Unsubscribe,
} from "./adapters/backendAdapter";
import {
  extractFsdFileName,
  formatFsdErrorMessage,
  notifyMissingAssets,
  setSavedFsdPath,
} from "./lib/fsdArchiveUi";
import { notify } from "./lib/notify";
import { useTheme } from "./composables/useTheme";
import { useGrid, useRuler } from "./composables/useViewport";

const hasTauriRuntime = Boolean(
  (globalThis as { __TAURI_INTERNALS__?: { invoke?: unknown } }).__TAURI_INTERNALS__?.invoke
);
const isMacOS =
  typeof navigator !== "undefined" &&
  /Mac|iPhone|iPad/.test(navigator.platform || navigator.userAgent);
const showCustomTitlebar = !hasTauriRuntime || !isMacOS;
const adapter: BackendAdapter = hasTauriRuntime ? new TauriAdapter() : new PersistedMockAdapter();
const { toggleTheme } = useTheme();
const { toggleGrid } = useGrid();
const { toggleRuler } = useRuler();

const SHARED_SPACE_STORAGE_KEY = "fsd.workspace.sharedSpaces";

interface SharedSpaceEntry {
  spaceLabel: string;
  role: "Can edit" | "Can view" | "Kicked";
  peersOnline: number;
}

function persistSharedSpace(
  boardId: string,
  joinCode: string,
  peersOnline: number,
  title?: string
): void {
  try {
    const raw = localStorage.getItem(SHARED_SPACE_STORAGE_KEY);
    const entries: Record<string, SharedSpaceEntry> = raw ? JSON.parse(raw) : {};
    const cleanTitle = title
      ?.trim()
      .replace(/\.fsd$/i, "")
      .trim();
    const slug = joinCode.split("/").filter(Boolean).pop() || "";
    const spaceLabel =
      cleanTitle ||
      (slug &&
      !slug.startsWith("mock-invite:") &&
      !slug.startsWith("fsd-invite:") &&
      !slug.startsWith("{")
        ? slug.slice(0, 24)
        : boardId);
    entries[boardId] = {
      spaceLabel,
      role: "Can edit",
      peersOnline: Math.max(0, peersOnline),
    };
    localStorage.setItem(SHARED_SPACE_STORAGE_KEY, JSON.stringify(entries));
  } catch {
    // Bỏ qua khi storage không khả dụng.
  }
}

function clearSharedSpace(boardId: string): void {
  try {
    const raw = localStorage.getItem(SHARED_SPACE_STORAGE_KEY);
    if (!raw) return;
    const entries: Record<string, SharedSpaceEntry> = JSON.parse(raw);
    if (boardId in entries) {
      delete entries[boardId];
      localStorage.setItem(SHARED_SPACE_STORAGE_KEY, JSON.stringify(entries));
    }
  } catch {
    // Bỏ qua khi storage không khả dụng.
  }
}

const activeBoard = ref<BoardMeta | null>(null);
const activeInitialTabId = ref<string | null>(null);
const shortcutsOpen = ref(false);
const mcpOpen = ref(false);
const mcpBridgeActive = ref(false);
const editorRef = ref<InstanceType<typeof EditorView> | null>(null);
const archiveInputRef = ref<HTMLInputElement | null>(null);
const isDraggingFsd = ref(false);
let unsubscribeMenu: Unsubscribe | null = null;
let unsubscribeFileDrop: Unsubscribe | null = null;

async function refreshMcpBridgeState(): Promise<void> {
  if (!hasTauriRuntime || !adapter.getMcpServerInfo) return;
  try {
    const info = await adapter.getMcpServerInfo();
    mcpBridgeActive.value = info.bridgeActive;
  } catch {
    mcpBridgeActive.value = false;
  }
}

function openBoardWithTab(board: BoardMeta, tabId?: string): void {
  activeInitialTabId.value = tabId ?? null;
  activeBoard.value = board;
}

function handleBoardRenamed(payload: { boardId: string; title: string }): void {
  if (activeBoard.value?.id === payload.boardId && activeBoard.value.title !== payload.title) {
    activeBoard.value = {
      ...activeBoard.value,
      title: payload.title,
    };
  }
}

async function createUntitledBoard(): Promise<void> {
  const id = String(Date.now());
  const now = new Date().toISOString();
  const meta: BoardMeta = {
    id,
    title: "Untitled",
    schemaVersion: CURRENT_SCHEMA_VERSION,
    appVersion: "0.1.0",
    createdAt: now,
    updatedAt: now,
  };
  try {
    const snapshot = await adapter.createBoard?.(meta);
    openBoardWithTab(snapshot?.meta ?? meta);
  } catch (err: unknown) {
    notify.error("Không thể tạo tệp mới", {
      description: err instanceof Error ? err.message : "Vui lòng thử lại sau.",
    });
  }
}

async function openFsdAtPath(filePath: string, displayName?: string): Promise<void> {
  try {
    if (!adapter.openFsdArchive) {
      notify.error("Không hỗ trợ mở tệp .fsd", {
        description: "Tính năng này chỉ khả dụng trên ứng dụng máy tính.",
      });
      return;
    }
    const result = await adapter.openFsdArchive(filePath);
    if (adapter.mode === "tauri") {
      setSavedFsdPath(result.snapshot.meta.id, filePath);
    }
    const fileName = displayName ?? extractFsdFileName(filePath);
    notifyMissingAssets(result.missingAssets, (msg) =>
      notify.warning("Một số tài nguyên bị thiếu", { description: msg })
    );
    notify.success(
      result.role === "kicked"
        ? `Đã mở ${fileName} (Đã bị đuổi khỏi phòng)`
        : result.role === "can_view"
          ? `Đã mở ${fileName} (Chỉ xem)`
          : `Đã mở ${fileName}`,
      { id: "open-fsd" }
    );
    openBoardWithTab(result.snapshot.meta);
  } catch (err: unknown) {
    notify.error("Không thể mở tệp .fsd", {
      description: formatFsdErrorMessage(err, "Tệp có thể bị hỏng hoặc không đúng định dạng."),
    });
  }
}

async function handleOpenArchive(): Promise<void> {
  if (adapter.pickOpenFsdPath) {
    try {
      const picked = await adapter.pickOpenFsdPath();
      if (!picked) return;
      await openFsdAtPath(picked);
    } catch (err: unknown) {
      notify.error("Không thể mở hộp thoại chọn tệp", {
        description: formatFsdErrorMessage(err, "Vui lòng thử lại."),
      });
    }
    return;
  }
  archiveInputRef.value?.click();
}

async function handleArchiveFileChange(event: Event): Promise<void> {
  const input = event.target as HTMLInputElement | null;
  const file = input?.files?.[0];
  if (input) input.value = "";
  if (!file) return;

  const filePath = (file as File & { path?: string }).path || file.name;
  await openFsdAtPath(filePath, file.name);
}

function handleMenuAction(action: FileMenuAction): void {
  if (action === "new") void createUntitledBoard();
  else if (action === "open") void handleOpenArchive();
  else if (action === "save") void editorRef.value?.save();
  else if (action === "save_as") void editorRef.value?.saveAs();
  else if (action === "export") editorRef.value?.export();
  else if (action === "close") {
    activeInitialTabId.value = null;
    activeBoard.value = null;
  } else if (action === "mcp") {
    mcpOpen.value = true;
  } else if (action === "shortcuts") {
    shortcutsOpen.value = true;
  } else if (action === "toggle_theme") {
    toggleTheme();
  } else if (action === "toggle_grid") {
    toggleGrid();
  } else if (action === "toggle_ruler") {
    toggleRuler();
  }
}

function handleGlobalShortcut(e: KeyboardEvent): void {
  if (e.isComposing) return;
  const mod = e.ctrlKey || e.metaKey;
  if (!mod || e.altKey) return;
  const key = e.key.toLowerCase();
  if (key === "/") {
    e.preventDefault();
    shortcutsOpen.value = !shortcutsOpen.value;
    return;
  }
  if (key === "n" && !e.shiftKey) {
    e.preventDefault();
    handleMenuAction("new");
  } else if (key === "o" && !e.shiftKey) {
    e.preventDefault();
    handleMenuAction("open");
  } else if (key === "s" && activeBoard.value) {
    e.preventDefault();
    handleMenuAction(e.shiftKey ? "save_as" : "save");
  } else if (key === "e" && !e.shiftKey && activeBoard.value) {
    e.preventDefault();
    handleMenuAction("export");
  } else if (key === "w" && !e.shiftKey && activeBoard.value) {
    e.preventDefault();
    handleMenuAction("close");
  }
}

function handleFileDropEvent(event: FileDropEvent): void {
  if (event.kind === "leave") {
    isDraggingFsd.value = false;
    return;
  }
  const fsdPaths = event.paths.filter((p) => /\.fsd$/i.test(p));
  if (event.kind === "enter") {
    isDraggingFsd.value = fsdPaths.length > 0;
    return;
  }
  isDraggingFsd.value = false;
  if (fsdPaths.length === 0) return;
  void openFsdAtPath(fsdPaths[0]);
}

onMounted(async () => {
  window.addEventListener("keydown", handleGlobalShortcut);
  if (adapter.subscribeFileMenu) {
    unsubscribeMenu = await adapter.subscribeFileMenu(handleMenuAction).catch(() => null);
  }
  if (adapter.subscribeFileDrop) {
    unsubscribeFileDrop = await adapter.subscribeFileDrop(handleFileDropEvent).catch((err) => {
      console.error("[drag-drop] không đăng ký được fsd://file-drop:", err);
      return null;
    });
  }
  void refreshMcpBridgeState();
});

onBeforeUnmount(() => {
  window.removeEventListener("keydown", handleGlobalShortcut);
  unsubscribeMenu?.();
  unsubscribeMenu = null;
  unsubscribeFileDrop?.();
  unsubscribeFileDrop = null;
});
</script>

<template>
  <div class="flex h-full flex-col overflow-hidden">
    <WebMenuBar
      v-if="showCustomTitlebar"
      :has-active-board="Boolean(activeBoard)"
      :is-desktop="hasTauriRuntime"
      :board-title="activeBoard?.title"
      :mcp-active="mcpBridgeActive"
      @action="handleMenuAction"
    />
    <input
      ref="archiveInputRef"
      type="file"
      accept=".fsd"
      class="hidden"
      aria-label="Chọn tệp .fsd"
      @change="handleArchiveFileChange"
    />
    <div class="min-h-0 flex-1 overflow-hidden">
      <HomeView v-if="!activeBoard" :adapter="adapter" @open-board="openBoardWithTab" />
      <EditorView
        v-else
        ref="editorRef"
        :adapter="adapter"
        :board="activeBoard"
        :initial-tab-id="activeInitialTabId"
        @go-home="
          activeInitialTabId = null;
          activeBoard = null;
        "
        @board-renamed="handleBoardRenamed"
        @board-shared="
          persistSharedSpace($event.boardId, $event.joinCode, $event.peersOnline, $event.title)
        "
        @board-unshared="clearSharedSpace($event)"
      />
    </div>
  </div>
  <div
    v-if="isDraggingFsd"
    class="pointer-events-none fixed inset-0 z-50 flex items-center justify-center bg-[var(--bg-app)]/80 p-6 backdrop-blur-sm"
    aria-hidden="true"
  >
    <div
      class="flex flex-col items-center gap-2 rounded-2xl border-2 border-dashed border-[var(--accent-primary)] bg-[var(--bg-surface)] px-10 py-8 text-center shadow-lg"
    >
      <FileUp class="h-8 w-8 text-[var(--accent-primary)]" />
      <p class="text-base font-semibold text-[var(--text-primary)]">Thả tệp .fsd để mở</p>
      <p class="text-xs text-[var(--text-secondary)]">Tệp sẽ được mở và liên kết tự động lưu</p>
    </div>
  </div>
  <ShortcutsModal :open="shortcutsOpen" @close="shortcutsOpen = false" />
  <McpSettingsModal
    :open="mcpOpen"
    :adapter="adapter"
    :active-board="activeBoard"
    @close="
      mcpOpen = false;
      void refreshMcpBridgeState();
    "
  />
  <AppToaster :offset-bottom="activeBoard ? 112 : 24" />
</template>
