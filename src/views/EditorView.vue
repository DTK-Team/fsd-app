<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from "vue";
import { toast } from "vue-sonner";
import {
  CURRENT_SCHEMA_VERSION,
  type BoardAccessRole,
  type BoardMeta,
  type EphemeralPayload,
  type ShapeKind,
} from "@drawteam/contract";
import type { BackendAdapter, RoomPeerPresence, RoomTabMeta } from "../adapters/backendAdapter";
import {
  extractFsdFileName,
  formatFsdErrorMessage,
  getSavedFsdPath,
  notifyMissingAssets,
  resolveAccessRoleLabel,
  setSavedFsdPath,
} from "../lib/fsdArchiveUi";
import CanvasStage from "../components/canvas/CanvasStage.vue";
import AppTopbar, {
  type CollaboratorAvatar,
  type EditorDocTab,
} from "../components/layout/AppTopbar.vue";
import CanvasTabsBar from "../components/layout/CanvasTabsBar.vue";
import LeftSidebar from "../components/layout/LeftSidebar.vue";
import RightSidebar from "../components/layout/RightSidebar.vue";
import PropertiesPanel from "../components/inspector/PropertiesPanel.vue";
import CreateBoardDialog from "../components/dialogs/CreateBoardDialog.vue";
import ShareBoardModal from "../components/dialogs/ShareBoardModal.vue";
import {
  addBoardTab,
  getBoardTabs,
  removeBoardTab,
  renameBoardTab,
  setBoardTabs,
  type BoardTabEntry,
} from "../lib/workspace/boardTabs";

const props = defineProps<{
  adapter: BackendAdapter;
  board: BoardMeta;
  initialTabId?: string | null;
}>();

const emit = defineEmits<{
  (e: "go-home"): void;
  (
    e: "board-shared",
    payload: { boardId: string; joinCode: string; peersOnline: number; title?: string }
  ): void;
  (e: "board-unshared", boardId: string): void;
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
const PEER_COLORS = ["#10b981", "#7c3aed", "#d97706", "#2563eb", "#db2777", "#0891b2"] as const;

function peerColor(peerId: string): string {
  if (peerId === "local") return "#18181b";
  let hash = 0;
  for (let i = 0; i < peerId.length; i += 1) {
    hash = (hash * 31 + peerId.charCodeAt(i)) >>> 0;
  }
  return PEER_COLORS[hash % PEER_COLORS.length];
}

function peerInitials(displayName: string, peerId: string): string {
  const source = (displayName.trim() || peerId.trim() || "?").replace(/[^a-zA-Z0-9\p{L}\s]/gu, "");
  const parts = source.split(/\s+/).filter(Boolean);
  if (parts.length >= 2) {
    return `${parts[0][0]}${parts[parts.length - 1][0]}`.toUpperCase();
  }
  return source.slice(0, 2).toUpperCase() || "?";
}

const roomIsShared = ref(false);
const roomJoinCode = ref("");
const roomLocalRole = ref<BoardAccessRole>("can_edit");
const roomPeers = ref<RoomPeerPresence[]>([]);
const remoteCursors = ref<Record<string, EphemeralPayload>>({});
const canvasViewportRef = ref<HTMLDivElement | null>(null);
const showShareModal = ref(false);
const shareCreating = ref(false);
const shareClosing = ref(false);
const shareUpdatingPeerId = ref<string | null>(null);
const shareError = ref<string | null>(null);
let unsubscribeEphemeral: (() => void) | null = null;
let unsubscribeRoomState: (() => void) | null = null;
let unsubscribeFsdSync: (() => void) | null = null;
let fsdSyncBindToken = 0;
let lastCursorSentAt = 0;
let lastCursorSentX = -1;
let lastCursorSentY = -1;
let pendingCursorCoords: { x: number; y: number } | null = null;
let cursorTrailingTimer: ReturnType<typeof setTimeout> | null = null;
let cachedViewportRect: DOMRect | null = null;
let viewportResizeObserver: ResizeObserver | null = null;
const CURSOR_THROTTLE_MS = 30;
const CURSOR_EXPIRY_MS = 6000;
const CURSOR_LERP_ALPHA = 0.38;
const cursorExpiryTimers = new Map<string, ReturnType<typeof setTimeout>>();

interface CursorMotionState {
  targetX: number;
  targetY: number;
  currentX: number;
  currentY: number;
}
const cursorMotion = new Map<string, CursorMotionState>();
const cursorElementRefs = new Map<string, HTMLDivElement>();
let cursorRafId: number | null = null;

interface VisibleRemoteCursor {
  peerId: string;
  label: string;
  color: string;
}

const visibleRemoteCursors = computed<VisibleRemoteCursor[]>(() => {
  if (!roomIsShared.value) return [];
  const result: VisibleRemoteCursor[] = [];
  for (const payload of Object.values(remoteCursors.value)) {
    if (!payload.cursor || payload.peerId === "local") continue;
    const peer = roomPeers.value.find((p) => p.peerId === payload.peerId);
    const label =
      peer?.displayName?.trim() || payload.peerName?.trim() || payload.peerId.slice(0, 8);
    result.push({
      peerId: payload.peerId,
      label,
      color: peerColor(payload.peerId),
    });
  }
  return result;
});

function setCursorElementRef(peerId: string, el: Element | null): void {
  if (el instanceof HTMLDivElement) {
    cursorElementRefs.set(peerId, el);
    const motion = cursorMotion.get(peerId);
    if (motion) {
      el.style.transform = `translate3d(${motion.currentX}px, ${motion.currentY}px, 0)`;
    }
  } else {
    cursorElementRefs.delete(peerId);
  }
}

function stopCursorAnimationLoop(): void {
  if (cursorRafId !== null) {
    cancelAnimationFrame(cursorRafId);
    cursorRafId = null;
  }
}

function stepCursorAnimation(): void {
  let hasRemaining = false;
  for (const [peerId, motion] of cursorMotion) {
    const dx = motion.targetX - motion.currentX;
    const dy = motion.targetY - motion.currentY;
    if (Math.abs(dx) < 0.35 && Math.abs(dy) < 0.35) {
      motion.currentX = motion.targetX;
      motion.currentY = motion.targetY;
    } else {
      motion.currentX += dx * CURSOR_LERP_ALPHA;
      motion.currentY += dy * CURSOR_LERP_ALPHA;
      hasRemaining = true;
    }
    const el = cursorElementRefs.get(peerId);
    if (el) {
      el.style.transform = `translate3d(${motion.currentX}px, ${motion.currentY}px, 0)`;
    }
  }
  if (hasRemaining) {
    cursorRafId = requestAnimationFrame(stepCursorAnimation);
  } else {
    cursorRafId = null;
  }
}

function ensureCursorAnimationLoop(): void {
  if (cursorRafId === null) {
    cursorRafId = requestAnimationFrame(stepCursorAnimation);
  }
}

function invalidateViewportRect(): void {
  cachedViewportRect = null;
}

function getViewportRect(): DOMRect | null {
  const viewport = canvasViewportRef.value;
  if (!viewport) return null;
  if (!cachedViewportRect) {
    cachedViewportRect = viewport.getBoundingClientRect();
  }
  return cachedViewportRect;
}

function clearCursorExpiryTimers(): void {
  for (const timer of cursorExpiryTimers.values()) clearTimeout(timer);
  cursorExpiryTimers.clear();
  if (cursorTrailingTimer) {
    clearTimeout(cursorTrailingTimer);
    cursorTrailingTimer = null;
  }
  pendingCursorCoords = null;
  lastCursorSentX = -1;
  lastCursorSentY = -1;
  cursorMotion.clear();
  stopCursorAnimationLoop();
}

function scheduleCursorExpiry(peerId: string): void {
  const existing = cursorExpiryTimers.get(peerId);
  if (existing) clearTimeout(existing);
  cursorExpiryTimers.set(
    peerId,
    setTimeout(() => {
      cursorExpiryTimers.delete(peerId);
      cursorMotion.delete(peerId);
      if (!(peerId in remoteCursors.value)) return;
      const next = { ...remoteCursors.value };
      delete next[peerId];
      remoteCursors.value = next;
    }, CURSOR_EXPIRY_MS)
  );
}

const collaborators = computed<CollaboratorAvatar[]>(() => {
  if (!roomIsShared.value) return [];
  const seen = new Set<string>();
  const list: CollaboratorAvatar[] = [];
  const add = (id: string, displayName: string) => {
    if (!id || seen.has(id)) return;
    seen.add(id);
    const label = displayName.trim() || id;
    list.push({ id, initials: peerInitials(label, id), name: label, color: peerColor(id) });
  };
  for (const peer of roomPeers.value) if (peer.online) add(peer.peerId, peer.displayName);
  for (const payload of Object.values(remoteCursors.value)) add(payload.peerId, payload.peerName);
  return list;
});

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

const pageTabs = ref<BoardTabEntry[]>(getBoardTabs(props.board.id));
const activePageTabId = ref<string>(
  props.initialTabId && pageTabs.value.some((t) => t.id === props.initialTabId)
    ? props.initialTabId
    : (pageTabs.value[0]?.id ?? props.board.id)
);
const activeCanvasId = computed(() => activePageTabId.value || activeBoardId.value);

function syncPageTabsForBoard(boardId: string, preferredTabId?: string | null): void {
  const loaded = getBoardTabs(boardId);
  pageTabs.value = loaded;
  if (preferredTabId && loaded.some((t) => t.id === preferredTabId)) {
    activePageTabId.value = preferredTabId;
  } else {
    activePageTabId.value = loaded[0]?.id ?? boardId;
  }
}

async function handleSelectPageTab(tabId: string): Promise<void> {
  if (tabId === activePageTabId.value) return;
  const target = pageTabs.value.find((t) => t.id === tabId);
  if (target && props.adapter.createBoard) {
    try {
      const now = new Date().toISOString();
      await props.adapter.createBoard({
        id: target.id,
        title: target.title,
        schemaVersion: CURRENT_SCHEMA_VERSION,
        appVersion: "0.1.0",
        createdAt: now,
        updatedAt: now,
      });
    } catch (err: unknown) {
      toast.error(formatFsdErrorMessage(err, "Không thể mở tab."));
      return;
    }
  }
  activePageTabId.value = tabId;
  selectedIds.value = [];
}

function areTabsEqual(a: readonly BoardTabEntry[], b: readonly BoardTabEntry[]): boolean {
  if (a.length !== b.length) return false;
  return a.every(
    (tab, i) => tab.id === b[i]?.id && tab.title === b[i]?.title && tab.order === b[i]?.order
  );
}

async function syncTabsToRoom(boardId: string, nextTabs: BoardTabEntry[]): Promise<void> {
  if (!roomIsShared.value || !props.adapter.syncRoomTabs) return;
  try {
    await props.adapter.syncRoomTabs(boardId, nextTabs);
  } catch (err: unknown) {
    toast.error(formatFsdErrorMessage(err, "Không thể đồng bộ tab sang phòng P2P."));
  }
}

async function handleAddPageTab(): Promise<void> {
  if (!canEdit.value) {
    toast.warning("Bạn chỉ có quyền xem trong phòng này.");
    return;
  }
  const boardId = activeBoardId.value;
  const { tab, tabs: nextTabs } = addBoardTab(boardId);
  try {
    if (props.adapter.createBoard) {
      const now = new Date().toISOString();
      await props.adapter.createBoard({
        id: tab.id,
        title: tab.title,
        schemaVersion: CURRENT_SCHEMA_VERSION,
        appVersion: "0.1.0",
        createdAt: now,
        updatedAt: now,
      });
    }
  } catch (err: unknown) {
    removeBoardTab(boardId, tab.id);
    toast.error(formatFsdErrorMessage(err, "Không thể thêm tab mới."));
    return;
  }
  pageTabs.value = nextTabs;
  activePageTabId.value = tab.id;
  selectedIds.value = [];
  await syncTabsToRoom(boardId, nextTabs);
}

function handleRenamePageTab(tabId: string, nextTitle: string): void {
  if (!canEdit.value) return;
  const boardId = activeBoardId.value;
  const nextTabs = renameBoardTab(boardId, tabId, nextTitle);
  pageTabs.value = nextTabs;
  void syncTabsToRoom(boardId, nextTabs);
}

async function handleRemovePageTab(tabId: string): Promise<void> {
  if (!canEdit.value || pageTabs.value.length <= 1) return;
  const boardId = activeBoardId.value;
  const idx = pageTabs.value.findIndex((t) => t.id === tabId);
  const nextTabs = removeBoardTab(boardId, tabId);
  pageTabs.value = nextTabs;
  if (activePageTabId.value === tabId) {
    const fallback = nextTabs[Math.min(idx, nextTabs.length - 1)] ?? nextTabs[0];
    activePageTabId.value = fallback?.id ?? boardId;
    selectedIds.value = [];
  }
  if (tabId !== boardId && props.adapter.deleteBoard) {
    await props.adapter.deleteBoard(tabId).catch(() => undefined);
  }
  await syncTabsToRoom(boardId, nextTabs);
}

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
    syncPageTabsForBoard(newId, props.initialTabId);
  }
);

watch(activeBoardId, (boardId, prevBoardId) => {
  if (boardId === prevBoardId) return;
  syncPageTabsForBoard(boardId, boardId === props.board.id ? props.initialTabId : null);
});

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

async function exportBoardToPath(boardId: string, destPath: string): Promise<void> {
  if (!props.adapter.exportFsdArchive || exportingArchive.value) return;
  exportingArchive.value = true;
  try {
    await props.adapter.exportFsdArchive(boardId, destPath);
    if (props.adapter.mode === "tauri") {
      setSavedFsdPath(boardId, destPath);
    }
    const targetTab = tabs.value.find((t) => t.id === boardId);
    if (targetTab) targetTab.dirty = false;
    toast.success(`Đã lưu ${extractFsdFileName(destPath)}`);
  } catch (err: unknown) {
    toast.error(formatFsdErrorMessage(err, "Không thể lưu tệp .fsd."));
  } finally {
    exportingArchive.value = false;
  }
}

async function handleSaveAs(): Promise<void> {
  if (!canEdit.value) {
    toast.warning("Bạn chỉ có quyền xem trong phòng này.");
    return;
  }
  if (!props.adapter.exportFsdArchive) {
    toast.info("Adapter hiện tại chưa hỗ trợ xuất tệp .fsd.");
    return;
  }
  if (exportingArchive.value) return;

  const boardId = activeBoardId.value;
  const defaultName = formatDocTitle(activeBoardTitle.value);
  let destPath = defaultName;
  if (props.adapter.pickSaveFsdPath) {
    try {
      const picked = await props.adapter.pickSaveFsdPath(defaultName);
      if (!picked) return;
      destPath = picked;
    } catch (err: unknown) {
      toast.error(formatFsdErrorMessage(err, "Không thể mở hộp thoại lưu tệp .fsd."));
      return;
    }
  }
  await exportBoardToPath(boardId, destPath);
}

async function handleSave(): Promise<void> {
  if (!canEdit.value) {
    toast.warning("Bạn chỉ có quyền xem trong phòng này.");
    return;
  }
  if (!props.adapter.exportFsdArchive) {
    toast.info("Adapter hiện tại chưa hỗ trợ xuất tệp .fsd.");
    return;
  }
  if (exportingArchive.value) return;

  const boardId = activeBoardId.value;
  let existingPath: string | null = null;
  if (props.adapter.getLinkedFsdPath) {
    try {
      existingPath = await props.adapter.getLinkedFsdPath(boardId);
    } catch {
      existingPath = null;
    }
  }
  if (!existingPath && props.adapter.mode === "tauri") {
    existingPath = getSavedFsdPath(boardId);
  }
  if (!existingPath) {
    await handleSaveAs();
    return;
  }
  await exportBoardToPath(boardId, existingPath);
}

async function syncBoardAccessOnOpen(boardId: string): Promise<void> {
  if (props.adapter.mode === "mock" || !props.adapter.openFsdArchive) {
    if (!roomIsShared.value) {
      canEdit.value = true;
    }
    return;
  }
  try {
    const result = await props.adapter.openFsdArchive(`${boardId}.fsd`);
    if (!roomIsShared.value) {
      const resolved = resolveAccessRoleLabel(result.role);
      canEdit.value = resolved.canEdit;
    }
    notifyMissingAssets(result.missingAssets, (msg) => toast.warning(msg));
  } catch {
    if (!roomIsShared.value) {
      canEdit.value = true;
    }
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

async function handleRenameTab(tabId: string, newTitle: string) {
  if (!canEdit.value) {
    toast.warning("Bạn chỉ có quyền xem trong phòng này.");
    return;
  }
  const cleanTitle = newTitle
    .trim()
    .replace(/\.fsd$/i, "")
    .trim();
  if (!cleanTitle) return;
  const target = tabs.value.find((t) => t.id === tabId);
  if (!target) return;
  const previousTitle = target.title;
  target.title = formatDocTitle(cleanTitle);
  if (!props.adapter.renameBoard) return;
  try {
    const meta = await props.adapter.renameBoard(tabId, cleanTitle);
    target.title = formatDocTitle(meta.title);
    if (roomIsShared.value && tabId === activeBoardId.value) {
      emit("board-shared", {
        boardId: tabId,
        joinCode: roomJoinCode.value,
        peersOnline: Math.max(1, roomPeers.value.filter((p) => p.online).length),
        title: meta.title,
      });
    }
  } catch (err: unknown) {
    target.title = previousTitle;
    toast.error(formatFsdErrorMessage(err, "Không thể đổi tên tệp."));
  }
}

async function handleNewTab(): Promise<void> {
  if (!canEdit.value) return;
  const existingNames = new Set(tabs.value.map((t) => t.title.toLowerCase()));
  let title = "Untitled.fsd";
  let n = 2;
  while (existingNames.has(title.toLowerCase())) {
    title = `Untitled-${n}.fsd`;
    n += 1;
  }
  const id = `tab-${Date.now()}-${Math.random().toString(36).slice(2, 6)}`;
  const now = new Date().toISOString();
  const meta: BoardMeta = {
    id,
    title: title.replace(/\.fsd$/i, ""),
    schemaVersion: CURRENT_SCHEMA_VERSION,
    appVersion: "0.1.0",
    createdAt: now,
    updatedAt: now,
  };
  try {
    if (props.adapter.createBoard) {
      await props.adapter.createBoard(meta);
    }
  } catch (err: unknown) {
    toast.error(formatFsdErrorMessage(err, "Không thể tạo tab mới."));
    return;
  }
  tabs.value = [...tabs.value, { id, title, dirty: false }];
  activeTabId.value = id;
  selectedIds.value = [];
}

function handleCreateNewBoard() {
  // TODO(DRA-10): kết nối Tauri IPC tạo tệp .fsd thật khi DRA-10 hoàn tất.
  showCreateModal.value = false;
  toast.info("Tính năng tạo tệp .fsd mới đang được tích hợp (DRA-10).");
}

function applyRoomState(state: {
  joinCode: string;
  role: BoardAccessRole;
  peers: RoomPeerPresence[];
  isShared?: boolean;
  boardTitle?: string;
  tabs?: RoomTabMeta[];
}): void {
  const shared =
    state.isShared ?? (Boolean(state.joinCode) && !state.joinCode.startsWith("fsd-room:"));
  roomIsShared.value = shared;
  roomJoinCode.value = shared ? state.joinCode : "";
  roomLocalRole.value = state.role;
  roomPeers.value = shared ? state.peers : [];
  if (shared) {
    canEdit.value = state.role !== "can_view";
    const remoteTitle = state.boardTitle
      ?.trim()
      .replace(/\.fsd$/i, "")
      .trim();
    if (remoteTitle) {
      const target = tabs.value.find((t) => t.id === activeBoardId.value);
      const formatted = formatDocTitle(remoteTitle);
      if (target && target.title !== formatted) {
        target.title = formatted;
        emit("board-shared", {
          boardId: target.id,
          joinCode: roomJoinCode.value,
          peersOnline: Math.max(1, roomPeers.value.filter((p) => p.online).length),
          title: remoteTitle,
        });
      }
    }
    if (Array.isArray(state.tabs) && state.tabs.length > 0) {
      const nextTabs = setBoardTabs(activeBoardId.value, state.tabs);
      if (!areTabsEqual(pageTabs.value, nextTabs)) {
        pageTabs.value = nextTabs;
      }
      if (!nextTabs.some((t) => t.id === activePageTabId.value)) {
        activePageTabId.value = nextTabs[0]?.id ?? activeBoardId.value;
        selectedIds.value = [];
      }
    }
  }
}

function resetRoomState(): void {
  roomIsShared.value = false;
  roomJoinCode.value = "";
  roomLocalRole.value = "can_edit";
  roomPeers.value = [];
}

function handleShare() {
  shareError.value = null;
  showShareModal.value = true;
  void loadRoomPeers(activeBoardId.value);
}

async function handleCreateInvite(displayName: string): Promise<void> {
  if (!props.adapter.createRoomInvite) {
    shareError.value = "Adapter hiện tại chưa hỗ trợ tạo mã mời P2P.";
    return;
  }
  if (shareCreating.value) return;
  shareCreating.value = true;
  shareError.value = null;
  const boardId = activeBoardId.value;
  try {
    const joinCode = await props.adapter.createRoomInvite(
      boardId,
      displayName,
      getBoardTabs(boardId)
    );
    await loadRoomPeers(boardId);
    if (!roomIsShared.value && activeBoardId.value === boardId) {
      roomIsShared.value = true;
      roomJoinCode.value = joinCode;
      roomLocalRole.value = "can_edit";
      roomPeers.value = [{ peerId: "local", displayName, role: "can_edit", online: true }];
    }
    await navigator.clipboard?.writeText(joinCode).catch(() => undefined);
    emit("board-shared", {
      boardId,
      joinCode,
      peersOnline: Math.max(1, roomPeers.value.filter((p) => p.online).length),
      title: activeBoardTitle.value.replace(/\.fsd$/i, "").trim(),
    });
    toast.success("Đã tạo mã mời P2P và sao chép vào clipboard.");
  } catch (err: unknown) {
    shareError.value = formatFsdErrorMessage(err, "Không thể tạo mã mời P2P.");
  } finally {
    shareCreating.value = false;
  }
}

async function handleChangePeerRole(peerId: string, role: BoardAccessRole): Promise<void> {
  if (!props.adapter.setPeerRole) {
    shareError.value = "Adapter hiện tại chưa hỗ trợ đổi quyền thành viên.";
    return;
  }
  shareUpdatingPeerId.value = peerId;
  shareError.value = null;
  try {
    const nextState = await props.adapter.setPeerRole(activeBoardId.value, peerId, role);
    applyRoomState(nextState);
    toast.success(`Đã cập nhật quyền thành ${role === "can_edit" ? "Chỉnh sửa" : "Chỉ xem"}.`);
  } catch (err: unknown) {
    shareError.value = formatFsdErrorMessage(err, "Không thể cập nhật quyền thành viên.");
  } finally {
    shareUpdatingPeerId.value = null;
  }
}

async function handleStopSharing(): Promise<void> {
  if (!props.adapter.closeRoom) {
    resetRoomState();
    showShareModal.value = false;
    toast.info("Đã dừng chia sẻ tệp.");
    return;
  }
  if (shareClosing.value) return;
  shareClosing.value = true;
  shareError.value = null;
  try {
    const nextState = await props.adapter.closeRoom(activeBoardId.value);
    applyRoomState(nextState);
    canEdit.value = true;
    remoteCursors.value = {};
    emit("board-unshared", activeBoardId.value);
    toast.success("Đã dừng chia sẻ phòng P2P.");
  } catch (err: unknown) {
    shareError.value = formatFsdErrorMessage(err, "Không thể đóng phòng P2P.");
  } finally {
    shareClosing.value = false;
  }
}

async function loadRoomPeers(boardId: string): Promise<void> {
  if (!props.adapter.getRoomShareState) {
    if (activeBoardId.value === boardId) resetRoomState();
    return;
  }
  try {
    const state = await props.adapter.getRoomShareState(boardId);
    if (activeBoardId.value === boardId) {
      applyRoomState(state);
    }
  } catch {
    // Giữ nguyên trạng thái hiện tại nếu backend chưa sẵn sàng phòng P2P.
  }
}

async function bindEphemeralCursors(boardId: string): Promise<void> {
  unsubscribeEphemeral?.();
  unsubscribeEphemeral = null;
  unsubscribeRoomState?.();
  unsubscribeRoomState = null;
  clearCursorExpiryTimers();
  remoteCursors.value = {};
  resetRoomState();
  await loadRoomPeers(boardId);
  if (activeBoardId.value !== boardId) return;
  if (props.adapter.subscribeRoomState) {
    const unsubRoom = await props.adapter
      .subscribeRoomState(boardId, (state) => {
        if (activeBoardId.value === boardId) {
          applyRoomState(state);
        }
      })
      .catch(() => null);
    if (activeBoardId.value !== boardId) {
      unsubRoom?.();
      return;
    }
    unsubscribeRoomState = unsubRoom;
  }
  const unsubEphemeral = await props.adapter.subscribeEphemeral(boardId, (payload) => {
    if (!payload.cursor || activeBoardId.value !== boardId) return;
    if (payload.peerId === "local") return;
    const { x, y } = payload.cursor;
    const existingMotion = cursorMotion.get(payload.peerId);
    if (existingMotion) {
      existingMotion.targetX = x;
      existingMotion.targetY = y;
    } else {
      cursorMotion.set(payload.peerId, { targetX: x, targetY: y, currentX: x, currentY: y });
    }
    ensureCursorAnimationLoop();

    const prevMeta = remoteCursors.value[payload.peerId];
    if (!prevMeta || prevMeta.peerName !== payload.peerName) {
      remoteCursors.value = {
        ...remoteCursors.value,
        [payload.peerId]: payload,
      };
    }
    scheduleCursorExpiry(payload.peerId);
  });
  if (activeBoardId.value !== boardId) {
    unsubEphemeral();
    return;
  }
  unsubscribeEphemeral = unsubEphemeral;
}

function sendCursorPosition(x: number, y: number): void {
  if (!roomIsShared.value || !props.adapter.publishCursor) return;
  if (Math.abs(x - lastCursorSentX) < 1 && Math.abs(y - lastCursorSentY) < 1) return;
  lastCursorSentAt = performance.now();
  lastCursorSentX = x;
  lastCursorSentY = y;
  const localPeer = roomPeers.value.find((p) => p.peerId === "local");
  const payload: EphemeralPayload = {
    peerId: "local",
    peerName: localPeer?.displayName || "You",
    cursor: { x, y },
    selectedIds: selectedIds.value,
    draggingGhost: null,
  };
  void props.adapter.publishCursor(activeBoardId.value, payload);
}

function handlePointerMove(e: PointerEvent): void {
  if (!roomIsShared.value || !props.adapter.publishCursor) return;
  const rect = getViewportRect();
  if (!rect) return;
  const x = e.clientX - rect.left;
  const y = e.clientY - rect.top;
  if (x < 0 || y < 0 || x > rect.width || y > rect.height) return;

  const elapsed = performance.now() - lastCursorSentAt;
  if (elapsed >= CURSOR_THROTTLE_MS) {
    if (cursorTrailingTimer) {
      clearTimeout(cursorTrailingTimer);
      cursorTrailingTimer = null;
    }
    pendingCursorCoords = null;
    sendCursorPosition(x, y);
  } else {
    pendingCursorCoords = { x, y };
    if (!cursorTrailingTimer) {
      cursorTrailingTimer = setTimeout(() => {
        cursorTrailingTimer = null;
        if (pendingCursorCoords) {
          const next = pendingCursorCoords;
          pendingCursorCoords = null;
          sendCursorPosition(next.x, next.y);
        }
      }, CURSOR_THROTTLE_MS - elapsed);
    }
  }
}

function handleExport() {
  // TODO(DRA-19): kết nối hộp thoại xuất PDF / PNG.
  toast.info("Tính năng xuất PDF / PNG đang được tích hợp (DRA-19).");
}

function onKeyDown(e: KeyboardEvent) {
  const isMod = e.ctrlKey || e.metaKey;
  if (isMod && e.key.toLowerCase() === "s") {
    e.preventDefault();
    if (e.shiftKey) {
      void handleSaveAs();
    } else {
      void handleSave();
    }
  }
}

async function bindFsdSync(boardId: string): Promise<void> {
  const token = ++fsdSyncBindToken;
  unsubscribeFsdSync?.();
  unsubscribeFsdSync = null;
  if (!props.adapter.subscribeFsdSync) return;
  try {
    const unsub = await props.adapter.subscribeFsdSync(boardId, (event) => {
      if (event.ok) {
        const targetTab = tabs.value.find((t) => t.id === event.boardId);
        if (targetTab) targetTab.dirty = false;
        if (props.adapter.mode === "tauri") {
          setSavedFsdPath(event.boardId, event.path);
        }
        return;
      }
      toast.warning(
        `Tự động đồng bộ ${extractFsdFileName(event.path)} thất bại: ${event.error ?? "Lỗi ghi tệp"}`
      );
    });
    if (token !== fsdSyncBindToken) {
      unsub();
      return;
    }
    unsubscribeFsdSync = unsub;
  } catch {
    // Không chặn mở editor nếu không đăng ký được listener đồng bộ.
  }
}

watch(activeBoardId, (nextId) => {
  void bindEphemeralCursors(nextId);
  void bindFsdSync(nextId);
});

onMounted(() => {
  window.addEventListener("keydown", onKeyDown);
  window.addEventListener("resize", invalidateViewportRect);
  if (canvasViewportRef.value && typeof ResizeObserver !== "undefined") {
    viewportResizeObserver = new ResizeObserver(invalidateViewportRect);
    viewportResizeObserver.observe(canvasViewportRef.value);
  }
  void syncBoardAccessOnOpen(props.board.id);
  void bindEphemeralCursors(activeBoardId.value);
  void bindFsdSync(activeBoardId.value);
});

onBeforeUnmount(() => {
  fsdSyncBindToken += 1;
  window.removeEventListener("keydown", onKeyDown);
  window.removeEventListener("resize", invalidateViewportRect);
  viewportResizeObserver?.disconnect();
  viewportResizeObserver = null;
  invalidateViewportRect();
  clearCursorExpiryTimers();
  cursorElementRefs.clear();
  unsubscribeEphemeral?.();
  unsubscribeEphemeral = null;
  unsubscribeRoomState?.();
  unsubscribeRoomState = null;
  unsubscribeFsdSync?.();
  unsubscribeFsdSync = null;
});

defineExpose({ save: handleSave, saveAs: handleSaveAs });
</script>

<template>
  <div class="flex h-screen flex-col overflow-hidden bg-[var(--bg-app)] text-[var(--text-primary)]">
    <AppTopbar
      :tabs="tabs"
      :active-tab-id="activeTabId"
      :left-collapsed="leftCollapsed"
      :right-collapsed="rightCollapsed"
      :can-edit="canEdit"
      :is-shared="roomIsShared"
      :collaborators="collaborators"
      @go-home="emit('go-home')"
      @toggle-left="leftCollapsed = !leftCollapsed"
      @toggle-right="rightCollapsed = !rightCollapsed"
      @select-tab="handleSelectTab"
      @close-tab="handleCloseTab"
      @rename-tab="handleRenameTab"
      @new-tab="handleNewTab"
      @share="handleShare"
      @export="handleExport"
    />

    <div class="flex min-h-0 flex-1 overflow-hidden">
      <LeftSidebar :collapsed="leftCollapsed" :can-edit="canEdit" @add-shape="handleAddShape" />

      <main
        class="flex min-w-0 flex-1 flex-col overflow-hidden bg-[var(--bg-canvas)]"
        @pointermove="handlePointerMove"
      >
        <CanvasTabsBar
          :tabs="pageTabs"
          :active-tab-id="activePageTabId"
          :can-edit="canEdit"
          @select-tab="handleSelectPageTab"
          @add-tab="handleAddPageTab"
          @rename-tab="handleRenamePageTab"
          @remove-tab="handleRemovePageTab"
        />
        <div ref="canvasViewportRef" class="relative min-h-0 flex-1 overflow-hidden">
          <CanvasStage
            ref="canvas"
            :key="activeCanvasId"
            :adapter="adapter"
            :board-id="activeCanvasId"
            :can-edit="canEdit"
            @selection-change="selectedIds = $event"
          />
          <div
            v-if="roomIsShared && visibleRemoteCursors.length > 0"
            class="pointer-events-none absolute inset-0 z-20 overflow-hidden"
            aria-hidden="true"
          >
            <div
              v-for="cursor in visibleRemoteCursors"
              :key="cursor.peerId"
              :ref="(el) => setCursorElementRef(cursor.peerId, el as Element | null)"
              class="absolute left-0 top-0 will-change-transform"
            >
              <svg
                width="16"
                height="20"
                viewBox="0 0 16 20"
                fill="none"
                class="-ml-[1px] -mt-[1px] drop-shadow-sm"
              >
                <path
                  d="M1 1L14.5 9.5L8.2 11.1L5.2 18L1 1Z"
                  :fill="cursor.color"
                  stroke="#ffffff"
                  stroke-width="1.5"
                  stroke-linejoin="round"
                />
              </svg>
              <span
                class="-mt-1 ml-3 inline-block max-w-[140px] truncate rounded-full px-2 py-0.5 text-[11px] font-medium leading-tight text-white shadow-sm"
                :style="{ backgroundColor: cursor.color }"
              >
                {{ cursor.label }}
              </span>
            </div>
          </div>
        </div>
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
          :board-id="activeCanvasId"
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

    <ShareBoardModal
      :open="showShareModal"
      :file-name="activeBoardTitle"
      :is-shared="roomIsShared"
      :join-code="roomJoinCode"
      :local-role="roomLocalRole"
      :peers="roomPeers"
      :creating="shareCreating"
      :closing="shareClosing"
      :updating-peer-id="shareUpdatingPeerId"
      :error="shareError"
      @close="showShareModal = false"
      @create-invite="handleCreateInvite"
      @change-role="handleChangePeerRole"
      @stop-sharing="handleStopSharing"
      @copied="toast.success('Đã sao chép mã mời P2P.')"
      @clear-error="shareError = null"
    />
  </div>
</template>
