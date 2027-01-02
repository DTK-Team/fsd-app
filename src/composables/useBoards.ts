import { computed, ref } from "vue";
import type { BoardMeta } from "@fsd/contract";
import type { BackendAdapter, RoomPeerPresence, RoomShareState } from "../adapters/backendAdapter";
import { normalizeBoardBaseName, validateBoardName } from "../lib/home/boardValidation";
import {
  addBoardTab,
  clearBoardTabs,
  getBoardTabs,
  getChildTabIds,
  removeBoardTab,
  setBoardTabs,
  type BoardTabEntry,
} from "../lib/workspace/boardTabs";
import { isSheetMarker, readSheets } from "../lib/canvas/sheets";

export type WorkspaceFilter = "all" | "solo" | "team";
export type WorkspaceViewMode = "list" | "grid";
export type SpaceKind = "solo" | "team";

export interface WorkspaceBoardItem {
  id: string;
  name: string;
  space: SpaceKind;
  spaceLabel: string;
  role: "Local" | "Can edit" | "Can view" | "Kicked";
  isOwner?: boolean;
  peersOnline: number;
  peers?: RoomPeerPresence[];
  updatedAt: string;
  meta: BoardMeta;
  tabs: BoardTabEntry[];
}

export interface ParsedJoinCode {
  boardId: string;
  title: string;
  spaceLabel: string;
}

function topicIdToShortHex(rawTopicId: unknown): string | null {
  if (typeof rawTopicId === "string" && rawTopicId.trim().length > 0) {
    return rawTopicId.trim().replace(/^0x/i, "").slice(0, 8).toLowerCase();
  }
  if (
    Array.isArray(rawTopicId) &&
    rawTopicId.length >= 4 &&
    rawTopicId.every((n) => typeof n === "number" && n >= 0 && n <= 255)
  ) {
    return rawTopicId
      .slice(0, 4)
      .map((byte) => byte.toString(16).padStart(2, "0"))
      .join("");
  }
  return null;
}

function decodeCompactInviteTopicHex(rawCode: string): string | null {
  if (!rawCode.startsWith("fsd-invite:")) return null;
  const encoded = rawCode.slice("fsd-invite:".length).trim().replace(/=+$/, "");
  if (!encoded || !/^[A-Za-z0-9_-]+$/.test(encoded) || encoded.length % 4 === 1) {
    return null;
  }
  const base64 = encoded.replace(/-/g, "+").replace(/_/g, "/");
  const padded = base64 + "=".repeat((4 - (base64.length % 4)) % 4);
  try {
    const binary = atob(padded);
    if (binary.length < 34) return null;
    const version = binary.charCodeAt(0);
    const peerCount = binary.charCodeAt(1);
    if (version !== 1 || binary.length !== 34 + peerCount * 32) return null;
    let hex = "";
    for (let i = 2; i < 6; i += 1) {
      hex += binary.charCodeAt(i).toString(16).padStart(2, "0");
    }
    return hex;
  } catch {
    return null;
  }
}

export function parseJoinCode(rawCode: string, isMockMode: boolean): ParsedJoinCode | null {
  const trimmed = rawCode.trim();
  if (!trimmed) return null;

  if (trimmed.startsWith("mock-invite:")) {
    if (!isMockMode) return null;
    const rawTarget = trimmed.slice("mock-invite:".length).trim();
    const safeId = rawTarget.replace(/[/\\]/g, "").replace(/\.\./g, "").trim();
    if (!safeId) return null;
    const title = `room-${safeId}`;
    return {
      boardId: safeId,
      title,
      spaceLabel: title,
    };
  }

  const compactHex = decodeCompactInviteTopicHex(trimmed);
  if (compactHex) {
    const title = `room-${compactHex}`;
    return {
      boardId: `p2p-${compactHex}`,
      title,
      spaceLabel: title,
    };
  }

  try {
    const parsed: unknown = JSON.parse(trimmed);
    if (typeof parsed !== "object" || parsed === null) return null;
    const topicHex = topicIdToShortHex((parsed as Record<string, unknown>).topic_id);
    if (!topicHex) return null;
    const title = `room-${topicHex}`;
    return {
      boardId: `p2p-${topicHex}`,
      title,
      spaceLabel: title,
    };
  } catch {
    return null;
  }
}

function formatPeerRole(
  role: "can_edit" | "can_view" | "kicked"
): "Can edit" | "Can view" | "Kicked" {
  if (role === "kicked") return "Kicked";
  return role === "can_edit" ? "Can edit" : "Can view";
}

const SHARED_SPACE_STORAGE_KEY = "fsd.workspace.sharedSpaces";

interface SharedSpaceEntry {
  spaceLabel: string;
  role: "Can edit" | "Can view" | "Kicked";
  peersOnline: number;
  isOwner?: boolean;
}

function readSharedSpaces(): Record<string, SharedSpaceEntry> {
  try {
    const raw = localStorage.getItem(SHARED_SPACE_STORAGE_KEY);
    if (!raw) return {};
    const parsed = JSON.parse(raw) as Record<string, SharedSpaceEntry>;
    return parsed && typeof parsed === "object" ? parsed : {};
  } catch {
    return {};
  }
}

function writeSharedSpaces(entries: Record<string, SharedSpaceEntry>): void {
  try {
    localStorage.setItem(SHARED_SPACE_STORAGE_KEY, JSON.stringify(entries));
  } catch {
    // Bỏ qua khi storage không khả dụng.
  }
}

function mapBoardMetaToItem(
  board: BoardMeta,
  sharedEntries: Record<string, SharedSpaceEntry>
): WorkspaceBoardItem {
  const rawName = board.title?.trim() || board.id;
  const baseName = rawName.replace(/\.fsd$/i, "").trim() || board.id;
  const name = `${baseName}.fsd`;
  const tabs = getBoardTabs(board.id);
  const shared = sharedEntries[board.id];
  if (shared) {
    return {
      id: board.id,
      name,
      space: "team",
      spaceLabel: baseName,
      role: shared.role,
      isOwner: shared.isOwner ?? shared.role === "Can edit",
      peersOnline: 0,
      updatedAt: board.updatedAt || "Vừa xong",
      meta: board,
      tabs,
    };
  }
  return {
    id: board.id,
    name,
    space: "solo",
    spaceLabel: "Solo (Local)",
    role: "Local",
    peersOnline: 0,
    updatedAt: board.updatedAt || "Vừa xong",
    meta: board,
    tabs,
  };
}

export function useBoards(adapter: BackendAdapter) {
  const items = ref<WorkspaceBoardItem[]>([]);
  const loading = ref(false);
  const error = ref<string | null>(null);
  const activeFilter = ref<WorkspaceFilter>("all");
  const activeView = ref<WorkspaceViewMode>("list");
  const searchQuery = ref("");

  const soloBoards = computed<BoardMeta[]>(() =>
    items.value.filter((i) => i.space === "solo").map((i) => i.meta)
  );

  const filteredItems = computed<WorkspaceBoardItem[]>(() => {
    const q = searchQuery.value.trim().toLowerCase();
    return items.value.filter((item) => {
      if (item.space === "team" && item.role === "Kicked") return false;
      const matchSpace = activeFilter.value === "all" || item.space === activeFilter.value;
      const matchQuery =
        !q || item.name.toLowerCase().includes(q) || item.spaceLabel.toLowerCase().includes(q);
      return matchSpace && matchQuery;
    });
  });

  const groupedTeamItems = computed<Record<string, WorkspaceBoardItem[]>>(() => {
    const groups: Record<string, WorkspaceBoardItem[]> = {};
    for (const item of filteredItems.value) {
      if (item.space !== "team") continue;
      (groups[item.spaceLabel] ??= []).push(item);
    }
    return groups;
  });

  const livePeersCount = computed<number>(() =>
    filteredItems.value.reduce((acc, i) => acc + i.peersOnline, 0)
  );

  async function readBoardSheetTabs(
    boardId: string,
    fallback: BoardTabEntry[]
  ): Promise<BoardTabEntry[]> {
    try {
      const snapshot = await adapter.openBoard(boardId);
      const markers = [];
      const nodeIds: string[] = [];
      for (const node of snapshot.nodes) {
        if (isSheetMarker(node.id)) markers.push(node);
        else nodeIds.push(node.id);
      }
      const sheets = readSheets(markers, nodeIds);
      if (sheets.length > 0) {
        return sheets.map((sheet, order) => ({
          id: sheet.id,
          title: sheet.title,
          order,
        }));
      }
    } catch {
      // Fallback sang tabs đã lưu nếu không mở được snapshot.
    }
    return fallback;
  }

  function countRemoteOnlinePeers(peers: readonly RoomPeerPresence[]): number {
    return peers.filter((peer) => peer.peerId !== "local" && peer.online).length;
  }

  function isPlaceholderBoardTitle(boardId: string, rawTitle: string): boolean {
    const title = rawTitle
      .trim()
      .replace(/\.fsd$/i, "")
      .trim();
    if (!title || title === boardId || title === `Board ${boardId}`) return true;
    if (boardId.startsWith("p2p-") && title === `room-${boardId.slice(4)}`) return true;
    return false;
  }

  function resolveRoomDisplayTitle(item: WorkspaceBoardItem, state: RoomShareState): string {
    const remoteTitle =
      state.boardTitle
        ?.trim()
        .replace(/\.fsd$/i, "")
        .trim() || "";
    if (remoteTitle && !isPlaceholderBoardTitle(item.id, remoteTitle)) {
      return remoteTitle;
    }
    return item.name.replace(/\.fsd$/i, "").trim() || item.id;
  }

  async function enrichWithRoomState(item: WorkspaceBoardItem): Promise<WorkspaceBoardItem | null> {
    const sheetTabs = await readBoardSheetTabs(item.id, item.tabs);
    const withSheets = { ...item, tabs: sheetTabs };
    if (!adapter.getRoomShareState) return withSheets;
    try {
      const state = await adapter.getRoomShareState(item.id);
      const isShared =
        state.isShared ?? (Boolean(state.joinCode) && !state.joinCode.startsWith("fsd-room:"));
      if (!isShared) {
        if (state.role === "kicked") {
          return null;
        }
        return withSheets.space === "team" ? { ...withSheets, peersOnline: 0 } : withSheets;
      }
      const onlineCount = countRemoteOnlinePeers(state.peers);
      const baseName = resolveRoomDisplayTitle(withSheets, state);
      const nextTabs =
        sheetTabs.length > 1
          ? sheetTabs
          : Array.isArray(state.tabs) && state.tabs.length > 0
            ? setBoardTabs(withSheets.id, state.tabs)
            : sheetTabs;
      return {
        ...withSheets,
        name: `${baseName}.fsd`,
        space: "team",
        spaceLabel: baseName,
        role: formatPeerRole(state.role),
        isOwner: state.isOwner ?? withSheets.isOwner,
        peersOnline: onlineCount,
        peers: state.peers,
        meta:
          withSheets.meta.title === baseName
            ? withSheets.meta
            : { ...withSheets.meta, title: baseName },
        tabs: nextTabs,
      };
    } catch {
      return withSheets;
    }
  }

  async function loadBoards(): Promise<void> {
    loading.value = true;
    error.value = null;
    try {
      const remoteBoards = await adapter.listBoards();
      const childTabIds = getChildTabIds();
      const sharedEntries = readSharedSpaces();
      const mappedRemote = await Promise.all(
        remoteBoards
          .filter((board) => !childTabIds.has(board.id))
          .map(async (board) => {
            const base = mapBoardMetaToItem(board, sharedEntries);
            const enriched = await enrichWithRoomState(base);
            if (!enriched) {
              clearBoardTabs(board.id);
              if (board.id in sharedEntries) {
                delete sharedEntries[board.id];
                writeSharedSpaces(sharedEntries);
              }
              return null;
            }
            if (enriched.space === "team") {
              sharedEntries[board.id] = {
                spaceLabel: enriched.name.replace(/\.fsd$/i, "").trim() || board.id,
                role:
                  enriched.role === "Kicked"
                    ? "Kicked"
                    : enriched.role === "Can view"
                      ? "Can view"
                      : "Can edit",
                peersOnline: enriched.peersOnline,
                isOwner: sharedEntries[board.id]?.isOwner ?? enriched.isOwner,
              };
              writeSharedSpaces(sharedEntries);
            }
            return enriched;
          })
      );
      const updatedChildTabIds = getChildTabIds();
      items.value = mappedRemote.filter(
        (item): item is WorkspaceBoardItem => item !== null && !updatedChildTabIds.has(item.id)
      );
    } catch (err: unknown) {
      error.value = err instanceof Error ? err.message : "Không thể tải danh sách trang.";
    } finally {
      loading.value = false;
    }
  }

  function createBoardItem(
    rawName: string,
    space: SpaceKind,
    targetSpaceLabel?: string
  ): { ok: true; item: WorkspaceBoardItem } | { ok: false; message: string } {
    const validationError = validateBoardName(
      rawName,
      items.value.map((i) => i.name)
    );
    if (validationError) {
      return { ok: false, message: validationError };
    }
    const trimmed = rawName.trim();
    const fileName = /\.fsd$/i.test(trimmed) ? trimmed : `${trimmed}.fsd`;
    const title = fileName.replace(/\.fsd$/i, "");
    const id = String(Date.now());
    const nowIso = new Date().toISOString();
    const resolvedSpaceLabel =
      space === "solo" ? "Solo (Local)" : targetSpaceLabel?.trim() || title;
    const newItem: WorkspaceBoardItem = {
      id,
      name: fileName,
      space,
      spaceLabel: resolvedSpaceLabel,
      role: space === "solo" ? "Local" : "Can edit",
      isOwner: space === "team",
      peersOnline: 0,
      updatedAt: "Vừa tạo",
      meta: {
        id,
        title,
        schemaVersion: 1,
        updatedAt: nowIso,
      } as BoardMeta,
      tabs: [{ id, title: "Trang 1", order: 0 }],
    };
    items.value = [newItem, ...items.value];
    return { ok: true, item: newItem };
  }

  async function renameBoardItem(
    boardId: string,
    rawTitle: string
  ): Promise<{ ok: true; item: WorkspaceBoardItem } | { ok: false; message: string }> {
    const target = items.value.find((item) => item.id === boardId);
    if (!target) {
      return { ok: false, message: "Không tìm thấy tệp." };
    }
    const cleanTitle = normalizeBoardBaseName(rawTitle);
    const validationError = validateBoardName(
      cleanTitle,
      items.value.filter((i) => i.id !== boardId).map((i) => i.name)
    );
    if (validationError) {
      return { ok: false, message: validationError };
    }
    const currentBase = normalizeBoardBaseName(target.name);
    if (cleanTitle === currentBase) {
      return { ok: true, item: target };
    }

    let nextMeta: BoardMeta = {
      ...target.meta,
      title: cleanTitle,
      updatedAt: new Date().toISOString(),
    };
    try {
      if (adapter.renameBoard) {
        try {
          nextMeta = await adapter.renameBoard(boardId, cleanTitle);
        } catch (renameErr: unknown) {
          const errMsg =
            typeof renameErr === "string"
              ? renameErr
              : renameErr instanceof Error
                ? renameErr.message
                : "";
          const isNotFound = /not found|không tìm thấy/i.test(errMsg);
          if (isNotFound && adapter.createBoard) {
            await adapter.createBoard(target.meta);
            nextMeta = await adapter.renameBoard(boardId, cleanTitle);
          } else {
            throw renameErr;
          }
        }
      }
    } catch (err: unknown) {
      const msg = typeof err === "string" ? err : err instanceof Error ? err.message : "";
      return {
        ok: false,
        message: msg.trim() || "Không thể đổi tên tệp.",
      };
    }

    const resolvedTitle = normalizeBoardBaseName(nextMeta.title ?? "") || cleanTitle;
    const nextFileName = `${resolvedTitle}.fsd`;
    const entries = readSharedSpaces();
    if (boardId in entries) {
      entries[boardId] = {
        ...entries[boardId],
        spaceLabel: resolvedTitle,
      };
      writeSharedSpaces(entries);
    }
    const updatedItem: WorkspaceBoardItem = {
      ...target,
      name: nextFileName,
      spaceLabel: target.space === "team" ? resolvedTitle : target.spaceLabel,
      updatedAt: nextMeta.updatedAt || target.updatedAt,
      meta: { ...target.meta, ...nextMeta, title: resolvedTitle },
    };
    items.value = items.value.map((item) => (item.id === boardId ? updatedItem : item));
    return { ok: true, item: updatedItem };
  }

  async function joinRoomWithBackend(
    rawCode: string,
    displayName: string,
    customSpaceName?: string
  ): Promise<{ ok: true; item: WorkspaceBoardItem } | { ok: false; message: string }> {
    const trimmedCode = rawCode.trim();
    if (!trimmedCode) {
      return { ok: false, message: "Vui lòng nhập mã mời P2P." };
    }
    const cleanCustomName = customSpaceName
      ?.trim()
      .replace(/\.fsd$/i, "")
      .trim();
    if (cleanCustomName) {
      const nameError = validateBoardName(cleanCustomName);
      if (nameError) {
        return { ok: false, message: nameError };
      }
    }
    if (!adapter.joinRoom) {
      return { ok: false, message: "Adapter hiện tại chưa hỗ trợ tham gia phòng P2P." };
    }
    const parsed = parseJoinCode(trimmedCode, adapter.mode === "mock");
    if (!parsed) {
      return {
        ok: false,
        message:
          adapter.mode === "mock"
            ? "Mã mời không hợp lệ. Dùng mã fsd-invite:..., mock-invite:<id> hoặc JSON cũ."
            : "Mã mời P2P không hợp lệ. Hãy dán đúng mã fsd-invite:... do chủ phòng tạo.",
      };
    }

    try {
      await adapter.joinRoom(
        parsed.boardId,
        trimmedCode,
        displayName.trim() || undefined,
        !cleanCustomName
      );
    } catch (err: unknown) {
      const message =
        typeof err === "string" && err.trim()
          ? err.trim()
          : err instanceof Error && err.message.trim()
            ? err.message.trim()
            : "Không thể tham gia phòng P2P.";
      return { ok: false, message };
    }

    let role: "Can edit" | "Can view" | "Kicked" = "Can view";
    let peersOnline = 0;
    let peers: RoomPeerPresence[] | undefined;
    let remoteTitle: string | undefined;
    if (adapter.getRoomShareState) {
      try {
        const state = await adapter.getRoomShareState(parsed.boardId);
        role = formatPeerRole(state.role);
        peersOnline = countRemoteOnlinePeers(state.peers);
        peers = state.peers;
        remoteTitle = state.boardTitle
          ?.trim()
          .replace(/\.fsd$/i, "")
          .trim();
      } catch {
        // Giữ mặc định Can view khi backend chưa trả danh sách peer.
      }
    }

    const existing = items.value.find((item) => item.id === parsed.boardId);
    const title =
      cleanCustomName ||
      (remoteTitle && !isPlaceholderBoardTitle(parsed.boardId, remoteTitle)
        ? remoteTitle
        : existing
          ? existing.name.replace(/\.fsd$/i, "")
          : parsed.title);
    const fileName = /\.fsd$/i.test(title) ? title : `${title}.fsd`;
    const baseTitle = fileName.replace(/\.fsd$/i, "");
    if (adapter.renameBoard && cleanCustomName) {
      await adapter.renameBoard(parsed.boardId, baseTitle).catch(() => undefined);
    }
    const meta: BoardMeta = existing?.meta
      ? { ...existing.meta, title: baseTitle, updatedAt: new Date().toISOString() }
      : {
          id: parsed.boardId,
          title: baseTitle,
          schemaVersion: 1,
          appVersion: "0.1.0",
          createdAt: new Date().toISOString(),
          updatedAt: new Date().toISOString(),
        };
    const entries = readSharedSpaces();
    const isOwner = existing?.isOwner ?? false;
    entries[parsed.boardId] = {
      spaceLabel: baseTitle,
      role,
      peersOnline,
      isOwner,
    };
    writeSharedSpaces(entries);
    const nextItem: WorkspaceBoardItem = {
      id: parsed.boardId,
      name: fileName,
      space: "team",
      spaceLabel: baseTitle,
      role,
      isOwner,
      peersOnline,
      peers,
      updatedAt: "Vừa kết nối",
      meta,
      tabs: getBoardTabs(parsed.boardId),
    };
    items.value = [nextItem, ...items.value.filter((item) => item.id !== parsed.boardId)];
    return { ok: true, item: nextItem };
  }

  async function deleteBoardItem(boardId: string): Promise<void> {
    if (adapter.deleteBoard) {
      await adapter.deleteBoard(boardId);
    }
    const childTabIds = clearBoardTabs(boardId);
    if (adapter.deleteBoard) {
      await Promise.all(
        childTabIds.map((tabId) => adapter.deleteBoard?.(tabId).catch(() => undefined))
      );
    }
    const entries = readSharedSpaces();
    if (boardId in entries) {
      delete entries[boardId];
      writeSharedSpaces(entries);
    }
    items.value = items.value.filter((item) => item.id !== boardId);
  }

  async function createTabInBoard(boardId: string, title?: string): Promise<BoardTabEntry | null> {
    const target = items.value.find((item) => item.id === boardId);
    if (!target) return null;
    const { tab, tabs } = addBoardTab(boardId, title);
    if (adapter.createBoard) {
      const now = new Date().toISOString();
      await adapter.createBoard({
        id: tab.id,
        title: tab.title,
        schemaVersion: target.meta.schemaVersion || 1,
        appVersion: target.meta.appVersion || "0.1.0",
        createdAt: now,
        updatedAt: now,
      });
    }
    items.value = items.value.map((item) => (item.id === boardId ? { ...item, tabs } : item));
    if (target.space === "team" && adapter.syncRoomTabs) {
      await adapter.syncRoomTabs(boardId, tabs);
    }
    return tab;
  }

  async function deleteTabInBoard(boardId: string, tabId: string): Promise<void> {
    const target = items.value.find((item) => item.id === boardId);
    if (!target || target.tabs.length <= 1) return;
    const nextTabs = removeBoardTab(boardId, tabId);
    if (tabId !== boardId && adapter.deleteBoard) {
      await adapter.deleteBoard(tabId).catch(() => undefined);
    }
    items.value = items.value.map((item) =>
      item.id === boardId ? { ...item, tabs: nextTabs } : item
    );
    if (target.space === "team" && adapter.syncRoomTabs) {
      await adapter.syncRoomTabs(boardId, nextTabs);
    }
  }

  function markBoardShared(
    boardId: string,
    spaceLabel?: string,
    peersOnline = 0,
    isOwner = true
  ): void {
    const entries = readSharedSpaces();
    const current = items.value.find((i) => i.id === boardId);
    const fallbackLabel = current ? current.name.replace(/\.fsd$/i, "").trim() : boardId;
    const resolvedLabel = spaceLabel?.trim() || fallbackLabel;
    const resolvedPeers = Math.max(0, peersOnline);
    entries[boardId] = {
      spaceLabel: resolvedLabel,
      role: "Can edit",
      peersOnline: resolvedPeers,
      isOwner,
    };
    writeSharedSpaces(entries);
    if (!current) return;
    items.value = items.value.map((item) =>
      item.id === boardId
        ? {
            ...item,
            space: "team",
            spaceLabel: resolvedLabel,
            role: "Can edit",
            isOwner,
            peersOnline: resolvedPeers,
            updatedAt: "Vừa chia sẻ",
          }
        : item
    );
  }

  function applyRoomShareUpdate(boardId: string, state: RoomShareState): void {
    const isShared =
      state.isShared ?? (Boolean(state.joinCode) && !state.joinCode.startsWith("fsd-room:"));
    const current = items.value.find((item) => item.id === boardId);
    if (!current) return;

    if (!isShared) {
      if (state.role === "kicked") {
        clearBoardTabs(boardId);
        const entries = readSharedSpaces();
        if (boardId in entries) {
          delete entries[boardId];
          writeSharedSpaces(entries);
        }
        items.value = items.value.filter((item) => item.id !== boardId);
        return;
      }
      if (current.space === "team" && (current.peersOnline !== 0 || current.peers !== undefined)) {
        items.value = items.value.map((item) =>
          item.id === boardId ? { ...item, peersOnline: 0, peers: undefined } : item
        );
      }
      return;
    }

    const onlineCount = countRemoteOnlinePeers(state.peers);
    const nextRole = formatPeerRole(state.role);
    const nextIsOwner = state.isOwner ?? current.isOwner;
    const nextTabs =
      Array.isArray(state.tabs) && state.tabs.length > 0
        ? setBoardTabs(boardId, state.tabs)
        : current.tabs;
    const baseName = resolveRoomDisplayTitle(current, state);

    const entries = readSharedSpaces();
    const prevEntry = entries[boardId];
    if (
      !prevEntry ||
      prevEntry.spaceLabel !== baseName ||
      prevEntry.role !== nextRole ||
      prevEntry.peersOnline !== onlineCount ||
      prevEntry.isOwner !== nextIsOwner
    ) {
      entries[boardId] = {
        spaceLabel: baseName,
        role: nextRole,
        peersOnline: onlineCount,
        isOwner: nextIsOwner,
      };
      writeSharedSpaces(entries);
    }

    items.value = items.value.map((item) =>
      item.id === boardId
        ? {
            ...item,
            name: `${baseName}.fsd`,
            space: "team",
            spaceLabel: baseName,
            role: nextRole,
            isOwner: nextIsOwner,
            peersOnline: onlineCount,
            peers: state.peers,
            meta: item.meta.title === baseName ? item.meta : { ...item.meta, title: baseName },
            tabs: nextTabs,
          }
        : item
    );
  }

  function markBoardUnshared(boardId: string): void {
    const entries = readSharedSpaces();
    if (boardId in entries) {
      delete entries[boardId];
      writeSharedSpaces(entries);
    }
    items.value = items.value.map((item) =>
      item.id === boardId
        ? {
            ...item,
            space: "solo",
            spaceLabel: "Solo (Local)",
            role: "Local",
            peersOnline: 0,
            peers: undefined,
          }
        : item
    );
  }

  return {
    items,
    soloBoards,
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
  };
}
