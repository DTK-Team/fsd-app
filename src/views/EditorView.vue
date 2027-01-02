<script setup lang="ts">
import { computed, defineAsyncComponent, onBeforeUnmount, onMounted, ref, watch } from "vue";
import {
  AlertTriangle,
  ArrowLeft,
  DoorClosed,
  FileText,
  ShieldOff,
  WifiOff,
  X,
} from "lucide-vue-next";
import type {
  BoardAccessRole,
  BoardMeta,
  ConflictResolutionEntry,
  EphemeralPayload,
  NodeConflict,
  ShapeNode,
  StorageWarning,
} from "@fsd/contract";
import type { BackendAdapter, RoomPeerPresence, SnapshotSummary } from "../adapters/backendAdapter";
import {
  extractFsdFileName,
  formatFsdErrorMessage,
  getSavedFsdPath,
  resolveAccessRoleLabel,
  setSavedFsdPath,
} from "../lib/fsdArchiveUi";
import { validateBoardName } from "../lib/home/boardValidation";
import {
  formatPeerName,
  isRawPeerId,
  peerColor,
  peerInitials,
  readStoredDisplayName,
  sortRoomPeers,
} from "../lib/workspace/peerDisplay";
import { notify } from "../lib/notify";
import {
  createSheetView,
  loadActiveSheet,
  MAIN_SHEET_ID,
  saveActiveSheet,
} from "../lib/canvas/sheets";
import {
  projectRemoteCursor,
  screenToWorld,
  worldToScreen,
  type CursorEdge,
  type ProjectedRemoteCursor,
  type ViewportTransform,
} from "../lib/canvas/remoteCursor";
import CanvasStage from "../components/canvas/CanvasStage.vue";
import SheetTabs from "../components/canvas/SheetTabs.vue";
import AppTopbar, {
  type AutoSaveState,
  type CollaboratorAvatar,
} from "../components/layout/AppTopbar.vue";
import LeftSidebar from "../components/layout/LeftSidebar.vue";
import LayersPanel from "../components/layout/LayersPanel.vue";
import RightSidebar, { type SidebarTab } from "../components/layout/RightSidebar.vue";
import PropertiesPanel from "../components/inspector/PropertiesPanel.vue";
import SnapshotsPanel from "../components/inspector/SnapshotsPanel.vue";
import ExportModal from "../components/dialogs/ExportModal.vue";
import { usePngExport } from "../composables/usePngExport";

const ShareBoardModal = defineAsyncComponent(
  () => import("../components/dialogs/ShareBoardModal.vue")
);
const MergeDiffModal = defineAsyncComponent(
  () => import("../components/dialogs/MergeDiffModal.vue")
);

const props = defineProps<{
  adapter: BackendAdapter;
  board: BoardMeta;
  /** App.vue còn truyền vào; editor dùng sheet nên không đọc tới. */
  initialTabId?: string | null;
}>();

const emit = defineEmits<{
  (e: "go-home"): void;
  (e: "board-renamed", payload: { boardId: string; title: string }): void;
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

const roomIsShared = ref(false);
const roomJoinCode = ref("");
const roomLocalRole = ref<BoardAccessRole>("can_edit");
const roomClosedByOwner = ref(false);
const isKicked = computed(() => roomIsShared.value && roomLocalRole.value === "kicked");
const isAccessBlocked = computed(() => isKicked.value || roomClosedByOwner.value);
const roomLocalIsOwner = ref(false);
const roomPeers = ref<RoomPeerPresence[]>([]);
const roomConnectedPeerCount = ref(0);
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
let unsubscribeSnapshots: (() => void) | null = null;
let snapshotsBindToken = 0;
let lastCursorSentAt = 0;
let lastCursorSentX = -1;
let lastCursorSentY = -1;
let cursorSendInFlight = false;
let cursorSendToken = 0;
let hasPublishedSelection = false;
let pendingCursorCoords: { x: number; y: number } | null = null;
/** Vị trí chuột của mình trong vùng canvas lần gần nhất. */
let lastPointer: { x: number; y: number } | null = null;
let cursorTrailingTimer: ReturnType<typeof setTimeout> | null = null;
let cachedViewportRect: DOMRect | null = null;
let viewportResizeObserver: ResizeObserver | null = null;
const CURSOR_THROTTLE_MS = 45;
const CURSOR_EXPIRY_MS = 6000;
const CURSOR_SMOOTH_SPEED = 18;
const cursorExpiryTimers = new Map<string, ReturnType<typeof setTimeout>>();

interface CursorMotionState {
  targetX: number;
  targetY: number;
  currentX: number;
  currentY: number;
}
const cursorMotion = new Map<string, CursorMotionState>();
const cursorElementRefs = new Map<string, HTMLDivElement>();
const cursorProjections = ref<Record<string, ProjectedRemoteCursor>>({});
const lastRulerPeerCoords = new Map<string, { x: number; y: number }>();
let cursorRafId: number | null = null;
let lastCursorFrameAt = 0;

function getCurrentViewportTransform(): ViewportTransform {
  const stageApi = canvas.value;
  return {
    x: stageApi?.viewportPosition?.x ?? 0,
    y: stageApi?.viewportPosition?.y ?? 0,
    scale: stageApi?.scale ?? 1,
  };
}

function edgeAnchorClass(edge: CursorEdge | null): string {
  switch (edge) {
    case "right":
      return "-translate-x-full -translate-y-1/2";
    case "left":
      return "-translate-y-1/2";
    case "bottom":
      return "-translate-x-1/2 -translate-y-full";
    case "top":
      return "-translate-x-1/2";
    default:
      return "";
  }
}

function applyCursorProjection(peerId: string, motion: CursorMotionState): void {
  const rect = getViewportRect();
  const viewSize = rect
    ? { width: rect.width, height: rect.height }
    : { width: window.innerWidth, height: window.innerHeight };
  const projected = projectRemoteCursor(
    { x: motion.currentX, y: motion.currentY },
    getCurrentViewportTransform(),
    viewSize
  );
  const el = cursorElementRefs.get(peerId);
  if (el) {
    el.style.transform = `translate3d(${projected.x}px, ${projected.y}px, 0)`;
  }
  const prev = cursorProjections.value[peerId];
  if (
    !prev ||
    prev.offscreen !== projected.offscreen ||
    prev.edge !== projected.edge ||
    (projected.offscreen && Math.abs(prev.angleDeg - projected.angleDeg) >= 2)
  ) {
    cursorProjections.value = { ...cursorProjections.value, [peerId]: projected };
  }
}

function refreshAllCursorProjections(): void {
  for (const [peerId, motion] of cursorMotion) {
    applyCursorProjection(peerId, motion);
  }
}

function focusPeerCursor(peerId: string): void {
  const motion = cursorMotion.get(peerId);
  if (!motion) return;
  canvas.value?.focusWorldPoint(motion.targetX, motion.targetY);
}

interface VisibleRemoteCursor {
  peerId: string;
  label: string;
  color: string;
}

const visibleRemoteCursors = computed<VisibleRemoteCursor[]>(() => {
  if (!roomIsShared.value || isAccessBlocked.value) return [];
  const result: VisibleRemoteCursor[] = [];
  for (const payload of Object.values(remoteCursors.value)) {
    if (!payload.cursor || payload.peerId === "local") continue;
    const peer = roomPeers.value.find((p) => p.peerId === payload.peerId);
    const peerLabel =
      peer?.displayName && !isRawPeerId(peer.displayName, payload.peerId)
        ? peer.displayName.trim()
        : "";
    const payloadLabel =
      payload.peerName && !isRawPeerId(payload.peerName, payload.peerId)
        ? payload.peerName.trim()
        : "";
    const label = peerLabel || payloadLabel || formatPeerName(undefined, payload.peerId);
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
      applyCursorProjection(peerId, motion);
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

/** Vị trí trong vùng canvas của con trỏ người khác, theo zoom và cuộn của mình. */
function screenPointOf(motion: CursorMotionState): { x: number; y: number } {
  return worldToScreen({ x: motion.currentX, y: motion.currentY }, getCurrentViewportTransform());
}

/** Lựa chọn của người khác trên sheet này, để khoá các khối đó với mình. */
const peerHolds = computed(() =>
  visibleRemoteCursors.value.flatMap(({ peerId, label, color }) => {
    const ids = remoteCursors.value[peerId]?.selectedIds ?? [];
    return ids.length ? [{ ids, name: label, color }] : [];
  })
);

/** Gửi lại lựa chọn dù chuột đứng yên, kẻo bên kia tưởng mình đã rời và nhả khoá. */
function publishSelection(): void {
  if (!lastPointer && selectedIds.value.length === 0 && !hasPublishedSelection) return;
  const rect = getViewportRect();
  const at = lastPointer ?? (rect ? { x: rect.width / 2, y: rect.height / 2 } : { x: 0, y: 0 });
  const { x, y } = screenToWorld(at, getCurrentViewportTransform());
  hasPublishedSelection = selectedIds.value.length > 0;
  lastCursorSentX = Number.NaN;
  sendCursorPosition(x, y);
}
watch(selectedIds, publishSelection);
const selectionHeartbeat = setInterval(() => {
  if (selectedIds.value.length > 0) publishSelection();
}, CURSOR_EXPIRY_MS / 3);
onBeforeUnmount(() => clearInterval(selectionHeartbeat));

/** Đánh dấu chuột của người khác lên thước, đúng chỗ hình con trỏ đang hiện. */
function syncRulerPeers(): void {
  canvas.value?.setPeerPointers(
    visibleRemoteCursors.value.flatMap(({ peerId, label, color }) => {
      const motion = cursorMotion.get(peerId);
      return motion ? [{ ...screenPointOf(motion), id: peerId, name: label, color }] : [];
    })
  );
}

/** Đưa chỗ người đó đang trỏ tới (vị trí mới nhất, không phải vị trí đang lướt) vào giữa khung nhìn. */
function jumpToPeer(peerId: string): void {
  const motion = cursorMotion.get(peerId);
  if (!motion) return;
  const target = { x: motion.targetX, y: motion.targetY };
  canvas.value?.panToCenter(worldToScreen(target, getCurrentViewportTransform()));
}
// Người vào, người rời, hoặc canvas vừa dựng lại khi đổi sheet.
watch([visibleRemoteCursors, canvas], syncRulerPeers);

// Mình zoom hay cuộn: mốc trên thước bám theo, còn con trỏ mình đã trỏ sang chỗ mới trên bản vẽ.
watch(
  () => canvas.value?.view,
  () => {
    syncRulerPeers();
    if (lastPointer) queueCursor(lastPointer);
  }
);

function stepCursorAnimation(now: number): void {
  const dt =
    lastCursorFrameAt > 0
      ? Math.min(0.05, Math.max(0.001, (now - lastCursorFrameAt) / 1000))
      : 1 / 60;
  lastCursorFrameAt = now;
  const alpha = 1 - Math.exp(-CURSOR_SMOOTH_SPEED * dt);
  let hasRemaining = false;
  let rulerDirty = false;
  for (const [peerId, motion] of cursorMotion) {
    const dx = motion.targetX - motion.currentX;
    const dy = motion.targetY - motion.currentY;
    if (Math.abs(dx) < 0.35 && Math.abs(dy) < 0.35) {
      motion.currentX = motion.targetX;
      motion.currentY = motion.targetY;
    } else {
      motion.currentX += dx * alpha;
      motion.currentY += dy * alpha;
      hasRemaining = true;
    }
    applyCursorProjection(peerId, motion);
    const pt = screenPointOf(motion);
    const rx = Math.round(pt.x);
    const ry = Math.round(pt.y);
    const prev = lastRulerPeerCoords.get(peerId);
    if (!prev || prev.x !== rx || prev.y !== ry) {
      lastRulerPeerCoords.set(peerId, { x: rx, y: ry });
      rulerDirty = true;
    }
  }
  if (rulerDirty) syncRulerPeers();
  if (hasRemaining) {
    cursorRafId = requestAnimationFrame(stepCursorAnimation);
  } else {
    cursorRafId = null;
    lastCursorFrameAt = 0;
  }
}

function ensureCursorAnimationLoop(): void {
  if (cursorRafId === null) {
    lastCursorFrameAt = performance.now();
    cursorRafId = requestAnimationFrame(stepCursorAnimation);
  }
}

function invalidateViewportRect(): void {
  cachedViewportRect = null;
  if (cursorMotion.size > 0) {
    refreshAllCursorProjections();
  }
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
  cursorSendInFlight = false;
  cursorSendToken += 1;
  hasPublishedSelection = false;
  lastCursorSentX = -1;
  lastCursorSentY = -1;
  cursorMotion.clear();
  lastRulerPeerCoords.clear();
  cursorProjections.value = {};
  stopCursorAnimationLoop();
  lastCursorFrameAt = 0;
}

function removePeerCursor(peerId: string): void {
  const timer = cursorExpiryTimers.get(peerId);
  if (timer) {
    clearTimeout(timer);
    cursorExpiryTimers.delete(peerId);
  }
  cursorMotion.delete(peerId);
  lastRulerPeerCoords.delete(peerId);
  if (peerId in cursorProjections.value) {
    const nextProj = { ...cursorProjections.value };
    delete nextProj[peerId];
    cursorProjections.value = nextProj;
  }
  if (peerId in remoteCursors.value) {
    const next = { ...remoteCursors.value };
    delete next[peerId];
    remoteCursors.value = next;
  }
}

function scheduleCursorExpiry(peerId: string): void {
  const existing = cursorExpiryTimers.get(peerId);
  if (existing) clearTimeout(existing);
  cursorExpiryTimers.set(
    peerId,
    setTimeout(() => {
      cursorExpiryTimers.delete(peerId);
      removePeerCursor(peerId);
    }, CURSOR_EXPIRY_MS)
  );
}

const collaborators = computed<CollaboratorAvatar[]>(() => {
  if (!roomIsShared.value || isAccessBlocked.value) return [];
  const seen = new Set<string>();
  const list: CollaboratorAvatar[] = [];
  const add = (id: string, displayName: string) => {
    if (!id || seen.has(id)) return;
    seen.add(id);
    const label = formatPeerName(displayName, id);
    list.push({ id, initials: peerInitials(label, id), name: label, color: peerColor(id) });
  };
  for (const peer of sortRoomPeers(roomPeers.value)) {
    if (peer.online) add(peer.peerId, peer.displayName);
  }
  for (const payload of Object.values(remoteCursors.value)) add(payload.peerId, payload.peerName);
  return list;
});

const tabs = ref<{ id: string; title: string; dirty: boolean }[]>([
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

// ---------- Trạng thái tự động lưu ----------
const autoSaveState = ref<AutoSaveState>("saved");
const lastSavedAt = ref<string | null>(null);
let inFlightAutoSaveCount = 0;
let autoSaveSettleTimer: ReturnType<typeof setTimeout> | null = null;

function formatSavedTime(): string {
  return new Intl.DateTimeFormat("vi-VN", {
    hour: "2-digit",
    minute: "2-digit",
    second: "2-digit",
    hour12: false,
  }).format(new Date());
}

function clearAutoSaveSettleTimer(): void {
  if (autoSaveSettleTimer) {
    clearTimeout(autoSaveSettleTimer);
    autoSaveSettleTimer = null;
  }
}

const trackedAdapter = computed<BackendAdapter>(() => {
  const base = props.adapter;
  function wrapDispatch<TResult>(
    fn: (
      boardId: string,
      command: Parameters<BackendAdapter["dispatchCommand"]>[1]
    ) => Promise<TResult>
  ) {
    return async (
      boardId: string,
      command: Parameters<BackendAdapter["dispatchCommand"]>[1]
    ): Promise<TResult> => {
      inFlightAutoSaveCount += 1;
      clearAutoSaveSettleTimer();
      autoSaveState.value = "saving";
      try {
        const result = await fn.call(base, boardId, command);
        if (boardId === activeBoardId.value) {
          void refreshUndoRedoState(boardId);
        }
        inFlightAutoSaveCount = Math.max(0, inFlightAutoSaveCount - 1);
        if (inFlightAutoSaveCount === 0) {
          const settleMs = roomIsShared.value ? 600 : 450;
          autoSaveSettleTimer = setTimeout(() => {
            autoSaveSettleTimer = null;
            if (inFlightAutoSaveCount === 0) {
              autoSaveState.value = "saved";
              lastSavedAt.value = formatSavedTime();
            }
          }, settleMs);
        }
        return result;
      } catch (err) {
        inFlightAutoSaveCount = Math.max(0, inFlightAutoSaveCount - 1);
        clearAutoSaveSettleTimer();
        autoSaveState.value = "error";
        throw err;
      }
    };
  }
  return new Proxy(base, {
    get(target, prop, receiver) {
      if (prop === "dispatchCommand") {
        return wrapDispatch(target.dispatchCommand);
      }
      if (prop === "dispatchCommandDelta") {
        return target.dispatchCommandDelta ? wrapDispatch(target.dispatchCommandDelta) : undefined;
      }
      const value = Reflect.get(target, prop, receiver);
      return typeof value === "function" ? value.bind(target) : value;
    },
  });
});

watch(activeBoardId, () => {
  inFlightAutoSaveCount = 0;
  clearAutoSaveSettleTimer();
  autoSaveState.value = "saved";
  lastSavedAt.value = null;
});

// ---------- Sheet ----------
const activeSheetId = ref(loadActiveSheet(props.board.id));
const sheetAdapter = computed(() => createSheetView(trackedAdapter.value, activeSheetId.value));
/** Mỗi sheet một canvas riêng; sheet đầu giữ khóa cũ để không mất góc nhìn đã lưu. */
const sheetKey = computed(() =>
  activeSheetId.value === MAIN_SHEET_ID
    ? activeBoardId.value
    : `${activeBoardId.value}/${activeSheetId.value}`
);
watch(activeBoardId, (boardId) => (activeSheetId.value = loadActiveSheet(boardId)), {
  flush: "sync",
});

function handleSelectSheet(sheetId: string) {
  if (sheetId === activeSheetId.value) return;
  selectedIds.value = [];
  clearCursorExpiryTimers();
  remoteCursors.value = {};
  activeSheetId.value = sheetId;
  saveActiveSheet(activeBoardId.value, sheetId);
}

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

function handleAddBlock(blockId: string) {
  if (!canEdit.value) return;
  void canvas.value?.createBlockAt(blockId);
  if (activeTab.value) activeTab.value.dirty = true;
}

function stripFsdExtension(title: string): string {
  return title
    .trim()
    .replace(/\.fsd$/i, "")
    .trim();
}

function applyBoardTitle(boardId: string, rawTitle: string): void {
  const cleanTitle = stripFsdExtension(rawTitle);
  if (!cleanTitle) return;
  const formatted = formatDocTitle(cleanTitle);
  const targetTab = tabs.value.find((t) => t.id === boardId);
  if (targetTab && targetTab.title !== formatted) {
    targetTab.title = formatted;
  }
  emit("board-renamed", { boardId, title: cleanTitle });
}

async function handleRenameBoard(nextTitle: string): Promise<void> {
  if (!canEdit.value) {
    notify.readOnly();
    return;
  }
  const cleanTitle = stripFsdExtension(nextTitle);
  const boardId = activeBoardId.value;
  if (cleanTitle && stripFsdExtension(activeBoardTitle.value) === cleanTitle) return;

  const existingBoards = await props.adapter.listBoards().catch((err: unknown) => {
    console.error("Không thể tải danh sách tệp:", err);
    return [];
  });
  const validationError = validateBoardName(
    cleanTitle,
    existingBoards.filter((b) => b.id !== boardId).map((b) => b.title)
  );
  if (validationError) {
    notify.error("Không thể đổi tên tệp", { description: validationError });
    return;
  }

  if (!props.adapter.renameBoard) {
    applyBoardTitle(boardId, cleanTitle);
    return;
  }

  try {
    const updated = await props.adapter.renameBoard(boardId, cleanTitle);
    applyBoardTitle(boardId, updated.title);
    if (roomIsShared.value) {
      emit("board-shared", {
        boardId,
        joinCode: roomJoinCode.value,
        peersOnline: roomPeers.value.filter((p) => p.peerId !== "local" && p.online).length,
        title: updated.title,
      });
    }
    notify.success("Đã đổi tên tệp", { id: "rename-board" });
  } catch (err: unknown) {
    console.error("Không thể đổi tên tệp:", err);
    notify.error("Không thể đổi tên tệp", {
      description: formatFsdErrorMessage(err, "Vui lòng thử lại."),
    });
  }
}

watch(
  () => props.board.title,
  (nextTitle) => {
    const targetTab = tabs.value.find((t) => t.id === props.board.id);
    const formatted = formatDocTitle(nextTitle);
    if (targetTab && targetTab.title !== formatted) {
      targetTab.title = formatted;
    }
  }
);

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
    lastSavedAt.value = formatSavedTime();
    if (autoSaveState.value === "error") {
      autoSaveState.value = "saved";
    }
    const savedName = extractFsdFileName(destPath);
    applyBoardTitle(boardId, savedName);
    notify.success(`Đã lưu ${savedName}`, { id: "save-fsd" });
  } catch (err: unknown) {
    console.error("Không thể lưu tệp .fsd:", err);
    notify.error("Không thể lưu tệp", {
      description: formatFsdErrorMessage(err, "Kiểm tra quyền ghi thư mục và thử lại."),
      system: true,
    });
  } finally {
    exportingArchive.value = false;
  }
}

async function handleSaveAs(): Promise<void> {
  if (isAccessBlocked.value) return;
  if (!canEdit.value) {
    notify.readOnly();
    return;
  }
  if (!props.adapter.exportFsdArchive) {
    notify.info("Lưu tệp .fsd chỉ có trên bản máy tính");
    return;
  }
  if (exportingArchive.value) return;

  const boardId = activeBoardId.value;
  const defaultName = formatDocTitle(activeBoardTitle.value);
  let destPath = defaultName;
  if (props.adapter.pickSaveFsdPath) {
    try {
      const picked = await props.adapter.pickSaveFsdPath(defaultName, boardId);
      if (!picked) return;
      destPath = picked;
    } catch (err: unknown) {
      console.error("Không thể mở hộp thoại lưu tệp .fsd:", err);
      notify.error("Không thể mở hộp thoại lưu tệp", {
        description: formatFsdErrorMessage(err, "Vui lòng thử lại."),
      });
      return;
    }
  }
  await exportBoardToPath(boardId, destPath);
}

async function handleSave(): Promise<void> {
  if (isAccessBlocked.value) return;
  if (!canEdit.value) {
    notify.readOnly();
    return;
  }
  if (!props.adapter.exportFsdArchive) {
    notify.info("Lưu tệp .fsd chỉ có trên bản máy tính");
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
  } catch {
    if (!roomIsShared.value) {
      canEdit.value = true;
    }
  }
}

let lastNotifiedRoomKey: string | null = null;

function applyRoomState(state: {
  joinCode: string;
  role: BoardAccessRole;
  peers: RoomPeerPresence[];
  isShared?: boolean;
  isOwner?: boolean;
  boardTitle?: string;
  connectedPeerCount?: number;
}): void {
  const shared =
    state.isShared ?? (Boolean(state.joinCode) && !state.joinCode.startsWith("fsd-room:"));
  const kicked = shared && state.role === "kicked";
  const roomClosed = !shared && state.role === "kicked";
  const prevRole = roomIsShared.value ? roomLocalRole.value : null;
  roomIsShared.value = shared;
  roomLocalRole.value = state.role;
  roomClosedByOwner.value = roomClosed;
  if (kicked || roomClosed) {
    lastNotifiedRoomKey = `${activeBoardId.value}:${roomClosed ? "closed" : "kicked"}`;
    notify.dismiss("room-access-role");
    notify.dismiss("p2p-connection");
    notify.dismiss("close-room");
    roomJoinCode.value = "";
    roomLocalIsOwner.value = false;
    roomPeers.value = [];
    roomConnectedPeerCount.value = 0;
    canEdit.value = false;
    remoteCursors.value = {};
    clearCursorExpiryTimers();
    unsubscribeEphemeral?.();
    unsubscribeEphemeral = null;
    if (roomClosed) {
      unsubscribeRoomState?.();
      unsubscribeRoomState = null;
    }
    unsubscribeConflicts?.();
    unsubscribeConflicts = null;
    unsubscribeConflictsResolved?.();
    unsubscribeConflictsResolved = null;
    mergeConflicts.value = [];
    conflictError.value = null;
    showShareModal.value = false;
    selectedIds.value = [];
    if (offlineGraceTimer) {
      clearTimeout(offlineGraceTimer);
      offlineGraceTimer = null;
    }
    isOfflineShared.value = false;
    if (roomClosed) {
      emit("board-unshared", activeBoardId.value);
    }
    return;
  }
  roomJoinCode.value = shared ? state.joinCode : "";
  roomLocalIsOwner.value = shared ? Boolean(state.isOwner) : true;
  roomPeers.value = shared ? state.peers : [];
  roomConnectedPeerCount.value = shared ? (state.connectedPeerCount ?? 0) : 0;
  if (shared) {
    canEdit.value = state.role === "can_edit";
    const roomKey = `${activeBoardId.value}:${state.role}`;
    if (state.role === "can_view" && lastNotifiedRoomKey !== roomKey) {
      lastNotifiedRoomKey = roomKey;
      notify.info("Chế độ chỉ xem — không thể chỉnh sửa", {
        id: "room-access-role",
      });
    } else if (state.role === "can_edit" && prevRole === "can_view") {
      lastNotifiedRoomKey = roomKey;
      notify.success("Đã được cấp quyền chỉnh sửa", {
        id: "room-access-role",
      });
    } else if (state.role === "can_edit") {
      lastNotifiedRoomKey = roomKey;
    }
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
          peersOnline: roomPeers.value.filter((p) => p.peerId !== "local" && p.online).length,
          title: remoteTitle,
        });
      }
    }
  } else {
    lastNotifiedRoomKey = null;
  }
}

function resetRoomState(): void {
  lastNotifiedRoomKey = null;
  roomIsShared.value = false;
  roomJoinCode.value = "";
  roomLocalRole.value = "can_edit";
  roomClosedByOwner.value = false;
  roomLocalIsOwner.value = false;
  roomPeers.value = [];
  roomConnectedPeerCount.value = 0;
}

function handleShare() {
  if (isAccessBlocked.value) return;
  shareError.value = null;
  showShareModal.value = true;
  void loadRoomPeers(activeBoardId.value);
}

async function handleCreateInvite(displayName: string): Promise<void> {
  if (!props.adapter.createRoomInvite) {
    shareError.value = "Môi trường hiện tại chưa hỗ trợ chia sẻ phòng P2P.";
    return;
  }
  if (shareCreating.value) return;
  shareCreating.value = true;
  shareError.value = null;
  const boardId = activeBoardId.value;
  try {
    const joinCode = await props.adapter.createRoomInvite(boardId, displayName);
    await loadRoomPeers(boardId);
    if (!roomIsShared.value && activeBoardId.value === boardId) {
      roomIsShared.value = true;
      roomJoinCode.value = joinCode;
      roomLocalRole.value = "can_edit";
      roomLocalIsOwner.value = true;
      roomPeers.value = [
        { peerId: "local", displayName, role: "can_edit", online: true, isOwner: true },
      ];
    }
    const copied = await navigator.clipboard
      ?.writeText(joinCode)
      .then(() => true)
      .catch(() => false);
    notify.success(copied ? "Đã tạo và sao chép liên kết phòng" : "Đã tạo liên kết phòng", {
      id: "room-invite",
    });
    emit("board-shared", {
      boardId,
      joinCode,
      peersOnline: roomPeers.value.filter((p) => p.peerId !== "local" && p.online).length,
      title: activeBoardTitle.value.replace(/\.fsd$/i, "").trim(),
    });
  } catch (err: unknown) {
    shareError.value = formatFsdErrorMessage(err, "Không thể tạo mã mời P2P.");
  } finally {
    shareCreating.value = false;
  }
}

async function handleChangePeerRole(peerId: string, role: BoardAccessRole): Promise<void> {
  if (!props.adapter.setPeerRole) {
    shareError.value = "Môi trường hiện tại chưa hỗ trợ đổi quyền thành viên.";
    return;
  }
  shareUpdatingPeerId.value = peerId;
  shareError.value = null;
  try {
    const nextState = await props.adapter.setPeerRole(activeBoardId.value, peerId, role);
    applyRoomState(nextState);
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
    shareError.value = formatFsdErrorMessage(err, "Không thể cập nhật quyền thành viên.");
  } finally {
    shareUpdatingPeerId.value = null;
  }
}

async function handleKickPeer(peerId: string): Promise<void> {
  if (!props.adapter.kickPeer) {
    shareError.value = "Môi trường hiện tại chưa hỗ trợ đuổi thành viên.";
    return;
  }
  shareUpdatingPeerId.value = peerId;
  shareError.value = null;
  try {
    const nextState = await props.adapter.kickPeer(activeBoardId.value, peerId);
    applyRoomState(nextState);
    notify.success("Đã đuổi thành viên khỏi phòng", { id: "peer-role" });
  } catch (err: unknown) {
    shareError.value = formatFsdErrorMessage(err, "Không thể đuổi thành viên khỏi phòng.");
  } finally {
    shareUpdatingPeerId.value = null;
  }
}

async function handleStopSharing(): Promise<void> {
  if (!props.adapter.closeRoom) {
    resetRoomState();
    showShareModal.value = false;
    notify.info("Đã dừng chia sẻ tệp", { id: "close-room" });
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
    notify.success("Đã dừng chia sẻ phòng", { id: "close-room" });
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
  if (activeBoardId.value !== boardId || isAccessBlocked.value) return;
  if (props.adapter.subscribeRoomState) {
    const unsubRoom = await props.adapter
      .subscribeRoomState(boardId, (state) => {
        if (activeBoardId.value === boardId) {
          applyRoomState(state);
        }
      })
      .catch(() => null);
    if (activeBoardId.value !== boardId || isAccessBlocked.value) {
      unsubRoom?.();
      return;
    }
    unsubscribeRoomState = unsubRoom;
  }
  const unsubEphemeral = await props.adapter.subscribeEphemeral(boardId, (payload) => {
    if (isAccessBlocked.value || !payload.cursor || activeBoardId.value !== boardId) return;
    if (payload.peerId === "local") return;
    const cursorSheetId = payload.sheetId?.trim() || MAIN_SHEET_ID;
    if (cursorSheetId !== activeSheetId.value) {
      removePeerCursor(payload.peerId);
      return;
    }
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
    const isSameSelection = prevMeta?.selectedIds.join() === payload.selectedIds.join();
    if (!prevMeta || prevMeta.peerName !== payload.peerName || !isSameSelection) {
      remoteCursors.value = {
        ...remoteCursors.value,
        [payload.peerId]: payload,
      };
    }
    scheduleCursorExpiry(payload.peerId);
  });
  if (activeBoardId.value !== boardId || isAccessBlocked.value) {
    unsubEphemeral();
    return;
  }
  unsubscribeEphemeral = unsubEphemeral;
}

function sendCursorPosition(x: number, y: number): void {
  if (!roomIsShared.value || isAccessBlocked.value || !props.adapter.publishCursor) return;
  // Single-flight coalescing: nếu lệnh trước đang bay qua IPC/mạng, chỉ giữ tọa độ mới nhất để gửi kế tiếp.
  if (cursorSendInFlight) {
    pendingCursorCoords = { x, y };
    return;
  }
  // Toạ độ bản vẽ: nhích chưa tới 1px trên màn hình thì không gửi lại.
  const step = 1 / (canvas.value?.view.scale ?? 1);
  if (Math.abs(x - lastCursorSentX) < step && Math.abs(y - lastCursorSentY) < step) return;
  lastCursorSentAt = performance.now();
  lastCursorSentX = x;
  lastCursorSentY = y;
  cursorSendInFlight = true;
  const token = ++cursorSendToken;
  const localPeer = roomPeers.value.find((p) => p.peerId === "local");
  const payload: EphemeralPayload & { sheetId?: string | null } = {
    peerId: "local",
    peerName: localPeer?.displayName || "You",
    cursor: { x, y },
    selectedIds: selectedIds.value,
    draggingGhost: null,
    sheetId: activeSheetId.value,
  };
  void Promise.resolve(props.adapter.publishCursor(activeBoardId.value, payload))
    .catch(() => undefined)
    .finally(() => {
      if (token !== cursorSendToken) return;
      cursorSendInFlight = false;
      if (pendingCursorCoords && !cursorTrailingTimer) {
        const wait = Math.max(0, CURSOR_THROTTLE_MS - (performance.now() - lastCursorSentAt));
        cursorTrailingTimer = setTimeout(() => {
          cursorTrailingTimer = null;
          if (token !== cursorSendToken) return;
          if (pendingCursorCoords) {
            const next = pendingCursorCoords;
            pendingCursorCoords = null;
            sendCursorPosition(next.x, next.y);
          }
        }, wait);
      }
    });
}

function handlePointerMove(e: PointerEvent): void {
  if (!roomIsShared.value || isAccessBlocked.value || !props.adapter.publishCursor) return;
  const rect = getViewportRect();
  if (!rect) return;
  const x = e.clientX - rect.left;
  const y = e.clientY - rect.top;
  if (x < 0 || y < 0 || x > rect.width || y > rect.height) return;
  lastPointer = { x, y };
  queueCursor(lastPointer);
}

/** Gửi vị trí chuột (đổi sang toạ độ bản vẽ), tối đa một lần mỗi CURSOR_THROTTLE_MS. */
function queueCursor(screen: { x: number; y: number }): void {
  const { x, y } = screenToWorld(screen, getCurrentViewportTransform());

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

const {
  showExportModal,
  exportingPng,
  exportPngError,
  openExportModal,
  closeExportModal,
  clearExportError,
  runExportPng: handleExportPng,
} = usePngExport({
  adapter: props.adapter,
  getStageApi: () => canvas.value,
});

function handleExport() {
  if (isAccessBlocked.value) return;
  openExportModal();
}

function onKeyDown(e: KeyboardEvent) {
  if (isAccessBlocked.value) return;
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
        if (targetTab && !event.renamedFromFinder) {
          targetTab.dirty = false;
        }
        lastSavedAt.value = formatSavedTime();
        if (autoSaveState.value === "error") {
          autoSaveState.value = "saved";
        }
        if (props.adapter.mode === "tauri") {
          setSavedFsdPath(event.boardId, event.path);
        }
        if (event.title) {
          applyBoardTitle(event.boardId, event.title);
          if (event.renamedFromFinder) {
            notify.info(`Đã đổi tên thành ${formatDocTitle(event.title)}`, {
              id: "fsd-finder-rename",
            });
          }
        }
        return;
      }
      if (!event.ok) {
        autoSaveState.value = "error";
        console.warn("Tự động đồng bộ tệp .fsd thất bại:", event.path, event.error);
        notify.warning("Tự động lưu tệp .fsd thất bại", {
          description: event.error || "Kiểm tra lại vị trí tệp trên đĩa.",
          id: "fsd-autosync-err",
          system: true,
        });
      }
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

const mergeConflicts = ref<NodeConflict[]>([]);
const resolvingConflicts = ref(false);
const conflictError = ref<string | null>(null);
const storageWarnings = ref<StorageWarning[]>([]);
let unsubscribeConflicts: (() => void) | null = null;
let unsubscribeConflictsResolved: (() => void) | null = null;
let unsubscribeWarnings: (() => void) | null = null;
let conflictsBindToken = 0;

const isRoomDisconnected = computed(
  () =>
    roomIsShared.value &&
    !isAccessBlocked.value &&
    roomConnectedPeerCount.value === 0 &&
    !roomPeers.value.some((p) => p.peerId !== "local" && p.online)
);
const isOfflineShared = ref(false);
let offlineGraceTimer: ReturnType<typeof setTimeout> | null = null;
const OFFLINE_BANNER_GRACE_MS = 4000;
const notifiedWarningKeys = new Set<string>();

watch(
  [isRoomDisconnected, roomIsShared, isAccessBlocked],
  ([disconnected, shared, kicked]) => {
    if (shared && !kicked) {
      void notify.ensureSystemPermission();
    }
    if (offlineGraceTimer) {
      clearTimeout(offlineGraceTimer);
      offlineGraceTimer = null;
    }
    if (!shared || kicked || !disconnected) {
      if (isOfflineShared.value && shared && !kicked) {
        notify.success("Đã kết nối lại phòng", {
          id: "p2p-connection",
          system: "unfocused",
        });
      }
      isOfflineShared.value = false;
      return;
    }
    offlineGraceTimer = setTimeout(() => {
      offlineGraceTimer = null;
      if (isRoomDisconnected.value && !isOfflineShared.value) {
        isOfflineShared.value = true;
        notify.warning("Mất kết nối phòng — đang lưu cục bộ", {
          id: "p2p-connection",
          system: "unfocused",
        });
      }
    }, OFFLINE_BANNER_GRACE_MS);
  },
  { immediate: true }
);

const boardWarnings = computed(() =>
  storageWarnings.value.filter(
    (w) => w.boardId === activeBoardId.value || w.boardId === props.board.id
  )
);

watch(
  boardWarnings,
  (warnings) => {
    const activeKeys = new Set<string>();
    for (const warning of warnings) {
      const key = `${warning.boardId}:${warning.kind}`;
      activeKeys.add(key);
      if (!notifiedWarningKeys.has(key)) {
        notifiedWarningKeys.add(key);
        notify.warning(warning.message, {
          description: warning.detail || undefined,
          id: `storage-warning:${key}`,
          system: true,
        });
      }
    }
    for (const key of notifiedWarningKeys) {
      if (!activeKeys.has(key)) {
        notifiedWarningKeys.delete(key);
      }
    }
  },
  { immediate: true }
);

watch(
  () => mergeConflicts.value.length,
  (nextCount, prevCount = 0) => {
    if (nextCount > 0 && prevCount === 0) {
      notify.warning(`Có ${nextCount} xung đột cần hợp nhất`, {
        id: "merge-conflicts",
        system: true,
      });
    }
  }
);

const conflictTabLabels = computed<Record<string, string>>(() => {
  const map: Record<string, string> = {};
  for (const tab of tabs.value) {
    map[tab.id] = tab.title.replace(/\.fsd$/i, "").trim() || "Trang";
  }
  return map;
});

const conflictBaseNodes = ref<Record<string, ShapeNode>>({});
let conflictNodesToken = 0;

watch(
  () => [activeBoardId.value, mergeConflicts.value.length > 0] as const,
  async ([boardId, hasConflicts]) => {
    const token = ++conflictNodesToken;
    if (!hasConflicts) {
      conflictBaseNodes.value = {};
      return;
    }
    try {
      const snapshot = await props.adapter.openBoard(boardId);
      if (token !== conflictNodesToken) return;
      const map: Record<string, ShapeNode> = {};
      for (const node of snapshot.nodes) {
        map[`root::${node.id}`] = node;
      }
      for (const tab of snapshot.tabs ?? []) {
        for (const node of tab.nodes) {
          map[`${tab.id}::${node.id}`] = node;
        }
      }
      conflictBaseNodes.value = map;
    } catch {
      if (token === conflictNodesToken) {
        conflictBaseNodes.value = {};
      }
    }
  },
  { immediate: true }
);

// Khóa thao tác chỉnh sửa trên canvas và sidebar khi modal Diff View đang mở (spec 4A).
const effectiveCanEdit = computed(
  () => !isAccessBlocked.value && canEdit.value && mergeConflicts.value.length === 0
);

const readOnlyReason = computed<"kicked" | "conflict" | "view">(() => {
  if (isAccessBlocked.value) return "kicked";
  if (canEdit.value && mergeConflicts.value.length > 0) return "conflict";
  return "view";
});

const onlineConflictEditors = computed<RoomPeerPresence[]>(() =>
  roomPeers.value.filter((peer) => peer.online && peer.role === "can_edit")
);

async function bindMergeConflicts(boardId: string): Promise<void> {
  const token = ++conflictsBindToken;
  unsubscribeConflicts?.();
  unsubscribeConflicts = null;
  unsubscribeConflictsResolved?.();
  unsubscribeConflictsResolved = null;
  conflictError.value = null;
  if (isAccessBlocked.value) {
    mergeConflicts.value = [];
    return;
  }
  if (props.adapter.getMergeConflicts) {
    try {
      const existing = await props.adapter.getMergeConflicts(boardId);
      if (token === conflictsBindToken && !isAccessBlocked.value) {
        mergeConflicts.value = existing;
      }
    } catch {
      // Không chặn mở editor nếu không đọc được danh sách conflict.
    }
  } else {
    mergeConflicts.value = [];
  }
  if (props.adapter.subscribeMergeConflicts && !isAccessBlocked.value) {
    try {
      const unsub = await props.adapter.subscribeMergeConflicts(boardId, (conflicts) => {
        if (isAccessBlocked.value) return;
        mergeConflicts.value = conflicts;
        if (conflicts.length === 0) {
          conflictError.value = null;
        }
      });
      if (token !== conflictsBindToken || isAccessBlocked.value) {
        unsub();
        return;
      }
      unsubscribeConflicts = unsub;
    } catch {
      // Không chặn mở editor nếu không đăng ký được listener conflict.
    }
  }
  if (props.adapter.subscribeMergeConflictsResolved && !isAccessBlocked.value) {
    try {
      const unsubResolved = await props.adapter.subscribeMergeConflictsResolved(
        boardId,
        (event) => {
          if (isAccessBlocked.value) return;
          if (event.concurrent) {
            const title = event.resolvedByIsLocal
              ? "Đã giữ bản hợp nhất của bạn"
              : event.resolverName
                ? `Đã đồng bộ theo bản của ${event.resolverName}`
                : "Đã đồng bộ bản hợp nhất";
            notify.info(title, { id: "merge-conflict-resolved" });
          } else {
            const actor = event.resolverName?.trim();
            const countText =
              event.resolvedCount > 0 ? `${event.resolvedCount} xung đột` : "xung đột";
            notify.info(actor ? `${actor} đã hợp nhất ${countText}` : `Đã hợp nhất ${countText}`, {
              id: "merge-conflict-resolved",
            });
          }
        }
      );
      if (token !== conflictsBindToken || isAccessBlocked.value) {
        unsubResolved();
        return;
      }
      unsubscribeConflictsResolved = unsubResolved;
    } catch {
      // Không chặn mở editor nếu không đăng ký được listener thông báo giải quyết conflict.
    }
  }
}

async function bindStorageWarnings(): Promise<void> {
  unsubscribeWarnings?.();
  unsubscribeWarnings = null;
  if (props.adapter.getStorageWarnings) {
    try {
      storageWarnings.value = await props.adapter.getStorageWarnings();
    } catch {
      // Không chặn mở editor.
    }
  }
  if (!props.adapter.subscribeStorageWarnings) return;
  try {
    unsubscribeWarnings = await props.adapter.subscribeStorageWarnings((warnings) => {
      storageWarnings.value = warnings;
    });
  } catch {
    // Không chặn mở editor.
  }
}

async function handleResolveConflicts(choices: ConflictResolutionEntry[]): Promise<void> {
  if (!props.adapter.resolveMergeConflicts || resolvingConflicts.value) return;
  resolvingConflicts.value = true;
  conflictError.value = null;
  try {
    await props.adapter.resolveMergeConflicts(activeBoardId.value, choices);
    mergeConflicts.value = [];
    notify.success("Đã áp dụng bản hợp nhất", { id: "merge-conflict-resolved" });
  } catch (err: unknown) {
    conflictError.value =
      typeof err === "string"
        ? err
        : err instanceof Error
          ? err.message
          : "Không thể giải quyết xung đột.";
  } finally {
    resolvingConflicts.value = false;
  }
}

async function handleAutoMergeAllConflicts(): Promise<void> {
  if (!props.adapter.resolveMergeConflicts || resolvingConflicts.value) return;
  const firstId = mergeConflicts.value[0]?.id ?? "all";
  await handleResolveConflicts([{ conflictId: firstId, choice: "auto_merge_all" }]);
}

async function handleDismissBoardWarning(warning: StorageWarning): Promise<void> {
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

watch(
  () => [canvas.value?.scale, canvas.value?.viewportPosition?.x, canvas.value?.viewportPosition?.y],
  () => {
    if (cursorMotion.size > 0) {
      refreshAllCursorProjections();
    }
  }
);

watch(activeBoardId, (nextId) => {
  void bindEphemeralCursors(nextId);
  void bindFsdSync(nextId);
  void bindMergeConflicts(nextId);
  void bindSnapshotsSync(nextId);
});

watch(
  () => props.board.id,
  (nextId, prevId) => {
    if (prevId && prevId !== nextId) {
      void props.adapter.setRoomActive?.(prevId, false).catch(() => undefined);
    }
    if (nextId) {
      void props.adapter
        .setRoomActive?.(nextId, true, readStoredDisplayName() || undefined)
        .catch(() => undefined);
    }
  }
);

onMounted(() => {
  window.addEventListener("keydown", onKeyDown);
  window.addEventListener("resize", invalidateViewportRect);
  if (canvasViewportRef.value && typeof ResizeObserver !== "undefined") {
    viewportResizeObserver = new ResizeObserver(invalidateViewportRect);
    viewportResizeObserver.observe(canvasViewportRef.value);
  }
  void props.adapter
    .setRoomActive?.(props.board.id, true, readStoredDisplayName() || undefined)
    .catch(() => undefined);
  void syncBoardAccessOnOpen(props.board.id);
  void bindEphemeralCursors(activeBoardId.value);
  void bindFsdSync(activeBoardId.value);
  void bindMergeConflicts(activeBoardId.value);
  void bindSnapshotsSync(activeBoardId.value);
  void bindStorageWarnings();
  void loadSnapshots(activeBoardId.value);
  void refreshUndoRedoState(activeBoardId.value);
});

const canUndo = ref(false);
const canRedo = ref(false);
let undoRedoBusy = false;
let undoRedoLoadToken = 0;

async function refreshUndoRedoState(boardId: string): Promise<void> {
  const token = ++undoRedoLoadToken;
  if (!props.adapter.getUndoRedoState) {
    canUndo.value = false;
    canRedo.value = false;
    return;
  }
  try {
    const state = await props.adapter.getUndoRedoState(boardId);
    if (token !== undoRedoLoadToken || activeBoardId.value !== boardId) return;
    canUndo.value = state.canUndo;
    canRedo.value = state.canRedo;
  } catch (err: unknown) {
    console.warn("Không thể tải trạng thái Undo/Redo:", err);
  }
}

async function runUndoOrRedo(direction: "undo" | "redo"): Promise<void> {
  if (!effectiveCanEdit.value || undoRedoBusy) return;
  if (direction === "undo" && !canUndo.value) return;
  if (direction === "redo" && !canRedo.value) return;
  const boardId = activeBoardId.value;
  const invoke = direction === "undo" ? props.adapter.undoBoard : props.adapter.redoBoard;
  if (!invoke) return;
  undoRedoBusy = true;
  try {
    const res = await invoke.call(props.adapter, boardId);
    if (activeBoardId.value === boardId) {
      canUndo.value = res.canUndo;
      canRedo.value = res.canRedo;
      if (res.applied) {
        autoSaveState.value = "saved";
        lastSavedAt.value = formatSavedTime();
      }
    }
  } catch (err: unknown) {
    notify.error(
      formatFsdErrorMessage(
        err,
        direction === "undo" ? "Không thể hoàn tác thao tác." : "Không thể làm lại thao tác."
      ),
      { id: `history-${direction}-err` }
    );
  } finally {
    undoRedoBusy = false;
  }
}

function handleUndo(): void {
  void runUndoOrRedo("undo");
}

function handleRedo(): void {
  void runUndoOrRedo("redo");
}

const rightSidebarTab = ref<SidebarTab>("properties");
function showLayers() {
  rightCollapsed.value = false;
  rightSidebarTab.value = "layers";
}
const snapshotsList = ref<SnapshotSummary[]>([]);
const snapshotsLoading = ref(false);
const snapshotsCreating = ref(false);
const snapshotsRestoringId = ref<string | null>(null);
const snapshotsDeletingId = ref<string | null>(null);
const snapshotsError = ref<string | null>(null);
let snapshotsLoadToken = 0;

async function bindSnapshotsSync(boardId: string): Promise<void> {
  const token = ++snapshotsBindToken;
  unsubscribeSnapshots?.();
  unsubscribeSnapshots = null;
  if (!props.adapter.subscribeSnapshots) return;
  try {
    const unsub = await props.adapter.subscribeSnapshots(boardId, (items) => {
      if (token !== snapshotsBindToken || activeBoardId.value !== boardId) return;
      snapshotsLoadToken += 1;
      snapshotsList.value = items;
      snapshotsLoading.value = false;
      snapshotsError.value = null;
    });
    if (token !== snapshotsBindToken) {
      unsub();
      return;
    }
    unsubscribeSnapshots = unsub;
  } catch (err: unknown) {
    console.warn("Không thể đăng ký listener đồng bộ snapshot:", err);
  }
}

async function loadSnapshots(boardId = activeBoardId.value): Promise<void> {
  if (!props.adapter.listSnapshots) {
    snapshotsList.value = [];
    return;
  }
  const token = ++snapshotsLoadToken;
  snapshotsLoading.value = true;
  snapshotsError.value = null;
  try {
    const items = await props.adapter.listSnapshots(boardId);
    if (token === snapshotsLoadToken) {
      snapshotsList.value = items;
    }
  } catch (err: unknown) {
    if (token === snapshotsLoadToken) {
      snapshotsError.value = formatFsdErrorMessage(err, "Không thể tải danh sách snapshot.");
    }
  } finally {
    if (token === snapshotsLoadToken) {
      snapshotsLoading.value = false;
    }
  }
}

async function handleCreateSnapshot(label: string | null): Promise<void> {
  if (!props.adapter.createSnapshot || !canEdit.value || snapshotsCreating.value) return;
  snapshotsCreating.value = true;
  snapshotsError.value = null;
  try {
    await props.adapter.createSnapshot(activeBoardId.value, label, false);
    await loadSnapshots(activeBoardId.value);
    notify.success(label ? `Đã lưu mốc "${label}"` : "Đã lưu bản snapshot", {
      id: "snapshot-create",
    });
  } catch (err: unknown) {
    snapshotsError.value = formatFsdErrorMessage(err, "Không thể lưu bản snapshot.");
  } finally {
    snapshotsCreating.value = false;
  }
}

async function handleRestoreSnapshot(snapshotId: string): Promise<void> {
  if (!props.adapter.restoreSnapshot || !canEdit.value || snapshotsRestoringId.value) return;
  snapshotsRestoringId.value = snapshotId;
  snapshotsError.value = null;
  try {
    await props.adapter.restoreSnapshot(activeBoardId.value, snapshotId);
    await loadSnapshots(activeBoardId.value);
    void refreshUndoRedoState(activeBoardId.value);
    notify.success("Đã khôi phục phiên bản thành công!", { id: "snapshot-restore" });
  } catch (err: unknown) {
    snapshotsError.value = formatFsdErrorMessage(err, "Không thể khôi phục bản snapshot.");
  } finally {
    snapshotsRestoringId.value = null;
  }
}

async function handleDeleteSnapshot(snapshotId: string): Promise<void> {
  if (!props.adapter.deleteSnapshot || !canEdit.value || snapshotsDeletingId.value) return;
  snapshotsDeletingId.value = snapshotId;
  snapshotsError.value = null;
  try {
    await props.adapter.deleteSnapshot(activeBoardId.value, snapshotId);
    snapshotsList.value = snapshotsList.value.filter((item) => item.id !== snapshotId);
    notify.success("Đã xóa bản snapshot", { id: "snapshot-delete" });
  } catch (err: unknown) {
    snapshotsError.value = formatFsdErrorMessage(err, "Không thể xóa bản snapshot.");
  } finally {
    snapshotsDeletingId.value = null;
  }
}

watch(
  () => [canvas.value?.scale, canvas.value?.viewportPosition?.x, canvas.value?.viewportPosition?.y],
  () => {
    if (cursorMotion.size > 0) {
      refreshAllCursorProjections();
    }
  }
);

watch(activeBoardId, (nextId) => {
  canUndo.value = false;
  canRedo.value = false;
  void loadSnapshots(nextId);
  void refreshUndoRedoState(nextId);
});

watch(rightSidebarTab, (tab) => {
  if (tab === "history" && !rightCollapsed.value) {
    void loadSnapshots(activeBoardId.value);
  }
});

onBeforeUnmount(() => {
  fsdSyncBindToken += 1;
  conflictsBindToken += 1;
  snapshotsBindToken += 1;
  snapshotsLoadToken += 1;
  undoRedoLoadToken += 1;
  void props.adapter.setRoomActive?.(props.board.id, false).catch(() => undefined);
  window.removeEventListener("keydown", onKeyDown);
  window.removeEventListener("resize", invalidateViewportRect);
  viewportResizeObserver?.disconnect();
  viewportResizeObserver = null;
  invalidateViewportRect();
  clearCursorExpiryTimers();
  cursorElementRefs.clear();
  if (offlineGraceTimer) {
    clearTimeout(offlineGraceTimer);
    offlineGraceTimer = null;
  }
  clearAutoSaveSettleTimer();
  unsubscribeEphemeral?.();
  unsubscribeEphemeral = null;
  unsubscribeRoomState?.();
  unsubscribeRoomState = null;
  unsubscribeFsdSync?.();
  unsubscribeFsdSync = null;
  unsubscribeConflicts?.();
  unsubscribeConflicts = null;
  unsubscribeConflictsResolved?.();
  unsubscribeConflictsResolved = null;
  unsubscribeSnapshots?.();
  unsubscribeSnapshots = null;
  unsubscribeWarnings?.();
  unsubscribeWarnings = null;
});

defineExpose({ save: handleSave, saveAs: handleSaveAs, export: handleExport });
</script>

<template>
  <div
    v-if="isAccessBlocked"
    class="flex h-full flex-col overflow-hidden bg-[var(--bg-canvas)] text-[var(--text-primary)]"
  >
    <header
      class="flex h-12 shrink-0 items-center justify-between border-b border-[var(--border-default)] bg-[var(--bg-app)] px-4"
    >
      <button
        type="button"
        class="inline-flex h-8 cursor-pointer items-center gap-1.5 rounded-lg px-2.5 text-[13px] font-medium text-[var(--text-secondary)] transition hover:bg-[var(--bg-surface)] hover:text-[var(--text-primary)] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--accent-primary)]"
        @click="emit('go-home')"
      >
        <ArrowLeft class="h-4 w-4" aria-hidden="true" />
        <span>Trang chủ</span>
      </button>
      <span
        class="inline-flex items-center gap-1.5 rounded-full border border-[color-mix(in_srgb,var(--danger)_24%,transparent)] bg-[var(--danger-soft)] px-2.5 py-0.5 text-[11.5px] font-medium text-[var(--danger-text)]"
      >
        <span class="h-1.5 w-1.5 rounded-full bg-[var(--danger)]" aria-hidden="true" />
        {{ roomClosedByOwner ? "Phòng đã đóng" : "Đã thu hồi quyền" }}
      </span>
    </header>

    <main
      class="flex flex-1 items-center justify-center p-5 sm:p-8"
      style="
        background-image: radial-gradient(
          color-mix(in srgb, var(--canvas-grid) 75%, transparent) 1px,
          transparent 1px
        );
        background-size: 24px 24px;
      "
    >
      <section
        role="alert"
        aria-labelledby="access-revoked-title"
        aria-describedby="access-revoked-desc"
        class="w-full max-w-[440px] rounded-2xl border border-[var(--border-default)] bg-[var(--bg-elevated)] p-6 text-center shadow-[0_18px_40px_-20px_rgba(9,9,11,0.18),0_2px_8px_-2px_rgba(9,9,11,0.06)] sm:p-8"
      >
        <div
          class="mx-auto flex h-14 w-14 items-center justify-center rounded-2xl border border-[color-mix(in_srgb,var(--danger)_24%,transparent)] bg-[var(--danger-soft)] text-[var(--danger-text)]"
        >
          <DoorClosed v-if="roomClosedByOwner" class="h-6 w-6" aria-hidden="true" />
          <ShieldOff v-else class="h-6 w-6" aria-hidden="true" />
        </div>

        <h1
          id="access-revoked-title"
          class="mt-5 text-[19px] font-semibold leading-snug tracking-[-0.015em] text-[var(--text-primary)]"
        >
          {{
            roomClosedByOwner ? "Phòng cộng tác đã bị đóng" : "Bạn không còn quyền truy cập tệp này"
          }}
        </h1>
        <p
          id="access-revoked-desc"
          class="mt-2 text-[13.5px] leading-relaxed text-[var(--text-secondary)]"
        >
          {{
            roomClosedByOwner
              ? "Chủ phòng đã đóng hoặc xóa phòng cộng tác này. Toàn bộ nội dung bảng vẽ và quá trình đồng bộ dữ liệu đã được ngắt."
              : "Chủ phòng đã mời bạn rời khỏi phòng cộng tác. Toàn bộ nội dung bảng vẽ và quá trình đồng bộ dữ liệu đã được ngắt."
          }}
        </p>

        <div
          class="mt-6 space-y-2.5 rounded-xl border border-[var(--border-default)] bg-[var(--bg-surface)] px-3.5 py-3 text-left"
        >
          <div class="flex items-center gap-2.5 text-[12.5px]">
            <FileText class="h-4 w-4 shrink-0 text-[var(--text-secondary)]" aria-hidden="true" />
            <span class="min-w-0 flex-1 truncate font-medium text-[var(--text-primary)]">
              {{ activeBoardTitle }}
            </span>
          </div>
          <div
            class="flex items-center gap-2.5 border-t border-[var(--border-default)] pt-2.5 text-[12px] text-[var(--danger-text)]"
          >
            <WifiOff class="h-3.5 w-3.5 shrink-0" aria-hidden="true" />
            <span class="font-medium">Đã ngắt đồng bộ dữ liệu &amp; hiện diện</span>
          </div>
        </div>

        <button
          type="button"
          class="mt-6 inline-flex h-10 w-full cursor-pointer items-center justify-center gap-2 rounded-xl bg-[var(--primary)] px-4 text-[13.5px] font-semibold text-[var(--primary-fg)] transition hover:opacity-90 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--accent-primary)] focus-visible:ring-offset-2 focus-visible:ring-offset-[var(--bg-elevated)]"
          @click="emit('go-home')"
        >
          <ArrowLeft class="h-4 w-4" aria-hidden="true" />
          <span>Về trang chủ</span>
        </button>

        <p class="mt-4 text-[12px] leading-snug text-[var(--text-secondary)]">
          {{
            roomClosedByOwner
              ? "Cần tiếp tục cộng tác? Hãy liên hệ chủ phòng để nhận mã mời phòng mới."
              : "Cần truy cập lại? Hãy liên hệ chủ phòng để nhận mã mời mới."
          }}
        </p>
      </section>
    </main>
  </div>

  <div
    v-else
    class="flex h-full flex-col overflow-hidden bg-[var(--bg-app)] text-[var(--text-primary)]"
  >
    <AppTopbar
      :title="activeBoardTitle"
      :dirty="activeTab?.dirty"
      :left-collapsed="leftCollapsed"
      :right-collapsed="rightCollapsed"
      :can-edit="effectiveCanEdit"
      :read-only-reason="readOnlyReason"
      :can-undo="canUndo"
      :can-redo="canRedo"
      :renamable="effectiveCanEdit"
      :is-shared="roomIsShared"
      :is-offline="isOfflineShared"
      :auto-save-state="autoSaveState"
      :last-saved-at="lastSavedAt"
      :collaborators="collaborators"
      @go-home="emit('go-home')"
      @toggle-left="leftCollapsed = !leftCollapsed"
      @toggle-right="rightCollapsed = !rightCollapsed"
      @undo="handleUndo"
      @redo="handleRedo"
      @share="handleShare"
      @export="handleExport"
      @rename="handleRenameBoard"
    />

    <div
      v-for="warning in boardWarnings"
      :key="`${warning.boardId}:${warning.kind}`"
      class="flex items-center justify-between gap-2 border-b border-[color-mix(in_srgb,var(--warning)_30%,transparent)] bg-[var(--warning-soft)] px-4 py-1.5 text-xs text-[var(--warning-text)]"
      role="status"
    >
      <div class="flex min-w-0 items-center gap-2">
        <AlertTriangle class="h-3.5 w-3.5 shrink-0" aria-hidden="true" />
        <span class="truncate">{{ warning.message }}</span>
        <span v-if="warning.detail" class="hidden truncate text-[11px] opacity-90 sm:inline">
          ({{ warning.detail }})
        </span>
      </div>
      <button
        type="button"
        class="inline-flex h-6 w-6 shrink-0 cursor-pointer items-center justify-center rounded text-[var(--warning-text)] transition hover:bg-[color-mix(in_srgb,var(--warning)_16%,transparent)] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--warning)]"
        aria-label="Đóng cảnh báo"
        @click="handleDismissBoardWarning(warning)"
      >
        <X class="h-3.5 w-3.5" aria-hidden="true" />
      </button>
    </div>

    <div class="flex min-h-0 flex-1 overflow-hidden">
      <LeftSidebar
        :collapsed="leftCollapsed"
        :can-edit="effectiveCanEdit"
        @add-block="handleAddBlock"
      />

      <main
        class="flex min-w-0 flex-1 flex-col overflow-hidden bg-[var(--bg-canvas)]"
        @pointermove="handlePointerMove"
      >
        <div ref="canvasViewportRef" class="relative flex min-h-0 flex-1 flex-col overflow-hidden">
          <CanvasStage
            ref="canvas"
            :key="sheetKey"
            class="flex-1"
            :adapter="sheetAdapter"
            :board-id="activeBoardId"
            :view-key="sheetKey"
            :can-edit="effectiveCanEdit"
            @selection-change="selectedIds = $event"
            @undo="handleUndo"
            @redo="handleRedo"
            @show-layers="showLayers"
            @jump-to-peer="jumpToPeer"
            :peer-holds="peerHolds"
            @export-selected="handleExport"
          />
          <div
            v-if="roomIsShared && visibleRemoteCursors.length > 0"
            class="pointer-events-none absolute inset-0 z-20 overflow-hidden"
          >
            <div
              v-for="cursor in visibleRemoteCursors"
              :key="cursor.peerId"
              :ref="(el) => setCursorElementRef(cursor.peerId, el as Element | null)"
              class="absolute left-0 top-0 will-change-transform"
            >
              <button
                v-if="cursorProjections[cursor.peerId]?.offscreen"
                type="button"
                class="pointer-events-auto inline-flex cursor-pointer items-center gap-1 rounded-full px-2 py-0.5 text-[11px] font-medium leading-tight text-white shadow-md ring-1 ring-white/40 transition hover:brightness-110"
                :class="edgeAnchorClass(cursorProjections[cursor.peerId]?.edge ?? null)"
                :style="{ backgroundColor: cursor.color }"
                :title="cursor.label"
                @click="focusPeerCursor(cursor.peerId)"
              >
                <span class="max-w-[110px] truncate">{{ cursor.label }}</span>
                <svg
                  width="10"
                  height="10"
                  viewBox="0 0 10 10"
                  fill="none"
                  class="shrink-0"
                  :style="{
                    transform: `rotate(${cursorProjections[cursor.peerId]?.angleDeg ?? 0}deg)`,
                  }"
                  aria-hidden="true"
                >
                  <path d="M2 1.5L8 5L2 8.5V1.5Z" fill="currentColor" />
                </svg>
              </button>
              <template v-else>
                <svg
                  width="16"
                  height="20"
                  viewBox="0 0 16 20"
                  fill="none"
                  class="-ml-[1px] -mt-[1px] drop-shadow-sm"
                  aria-hidden="true"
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
              </template>
            </div>
          </div>
        </div>
        <SheetTabs
          :key="activeBoardId"
          :adapter="trackedAdapter"
          :board-id="activeBoardId"
          :active-id="activeSheetId"
          :can-edit="effectiveCanEdit"
          @select="handleSelectSheet"
        />
      </main>

      <RightSidebar
        v-model:active-tab="rightSidebarTab"
        :board="{ ...board, id: activeBoardId, title: activeBoardTitle.replace(/\.fsd$/i, '') }"
        :collapsed="rightCollapsed"
        :selected-count="selectedIds.length"
      >
        <template #layers>
          <LayersPanel
            v-if="canvas"
            :key="sheetKey"
            :layers="canvas.layers"
            :selected-ids="selectedIds"
            :can-edit="effectiveCanEdit"
            :can-group="canvas.canGroup"
            :can-ungroup="canvas.canUngroup"
            @select="canvas.selectLayer"
            @set-flags="canvas.setLayerFlags"
            @move="canvas.moveLayer"
            @rename="canvas.renameLayer"
            @group="canvas.group"
            @ungroup="canvas.ungroup"
          />
        </template>
        <template #snapshots-compact>
          <SnapshotsPanel
            compact
            :snapshots="snapshotsList"
            :can-edit="effectiveCanEdit"
            :read-only-reason="readOnlyReason"
            :is-shared="roomIsShared"
            :loading="snapshotsLoading"
            :creating="snapshotsCreating"
            :restoring-id="snapshotsRestoringId"
            :deleting-id="snapshotsDeletingId"
            :error="snapshotsError"
            @create="handleCreateSnapshot"
            @restore="handleRestoreSnapshot"
            @delete="handleDeleteSnapshot"
            @clear-error="snapshotsError = null"
            @view-all="rightSidebarTab = 'history'"
          />
        </template>
        <template #history>
          <SnapshotsPanel
            :snapshots="snapshotsList"
            :can-edit="effectiveCanEdit"
            :read-only-reason="readOnlyReason"
            :is-shared="roomIsShared"
            :loading="snapshotsLoading"
            :creating="snapshotsCreating"
            :restoring-id="snapshotsRestoringId"
            :deleting-id="snapshotsDeletingId"
            :error="snapshotsError"
            @create="handleCreateSnapshot"
            @restore="handleRestoreSnapshot"
            @delete="handleDeleteSnapshot"
            @clear-error="snapshotsError = null"
          />
        </template>
        <PropertiesPanel
          :key="sheetKey"
          :adapter="sheetAdapter"
          :board-id="activeBoardId"
          :selected-ids="selectedIds"
          :can-edit="effectiveCanEdit"
          :read-only-reason="readOnlyReason"
        />
      </RightSidebar>
    </div>

    <ShareBoardModal
      v-if="showShareModal"
      :open="showShareModal"
      :file-name="activeBoardTitle"
      :is-shared="roomIsShared"
      :join-code="roomJoinCode"
      :local-role="roomLocalRole"
      :local-is-owner="roomLocalIsOwner"
      :peers="roomPeers"
      :creating="shareCreating"
      :closing="shareClosing"
      :updating-peer-id="shareUpdatingPeerId"
      :error="shareError"
      @close="showShareModal = false"
      @create-invite="handleCreateInvite"
      @change-role="handleChangePeerRole"
      @kick-peer="handleKickPeer"
      @stop-sharing="handleStopSharing"
      @copied="notify.success('Đã sao chép liên kết phòng', { id: 'copy-invite' })"
      @clear-error="shareError = null"
    />

    <ExportModal
      :open="showExportModal"
      :board-title="activeBoardTitle"
      :nodes="canvas?.nodes ?? []"
      :selected-ids="selectedIds"
      :exporting="exportingPng"
      :error="exportPngError"
      @close="closeExportModal"
      @export="handleExportPng"
      @clear-error="clearExportError"
    />

    <MergeDiffModal
      v-if="mergeConflicts.length > 0 && canEdit"
      :open="mergeConflicts.length > 0 && canEdit"
      :conflicts="mergeConflicts"
      :can-edit="canEdit"
      :resolving="resolvingConflicts"
      :error="conflictError"
      :tab-labels="conflictTabLabels"
      :base-nodes="conflictBaseNodes"
      :online-editors="onlineConflictEditors"
      @resolve="handleResolveConflicts"
      @auto-merge-all="handleAutoMergeAllConflicts"
    />
  </div>
</template>
