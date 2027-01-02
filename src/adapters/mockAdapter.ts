import {
  CURRENT_SCHEMA_VERSION,
  INVALID_FSD_MESSAGE,
  type BoardAccessRole,
  type BoardCommand,
  type BoardDelta,
  type BoardMeta,
  type BoardSnapshot,
  type ConflictResolutionEntry,
  type EphemeralPayload,
  type NodeConflict,
  type OpenFsdResult,
  type ShapeNode,
  type ShapeTransform,
  type StorageWarning,
  type StorageWarningKind,
} from "@fsd/contract";
import type {
  BackendAdapter,
  BoardDeltaListener,
  EphemeralListener,
  McpServerInfo,
  RoomShareState,
  SnapshotSummary,
  UndoRedoResult,
  UndoRedoState,
  Unsubscribe,
} from "./backendAdapter";
import { normalizeBoardBaseName, validateBoardName } from "../lib/home/boardValidation";

const DEFAULT_BOARD_ID = "board-starter";
const MAX_MOCK_UNDO_STEPS = 100;

function cloneNodes(nodes: readonly ShapeNode[]): ShapeNode[] {
  return nodes.map((node) => ({ ...node, style: { ...node.style } }));
}

function diffNodes(prev: readonly ShapeNode[], next: readonly ShapeNode[]): BoardDelta {
  const prevMap = new Map(prev.map((n) => [n.id, n]));
  const nextIds = new Set(next.map((n) => n.id));
  const added: ShapeNode[] = [];
  const updated: ShapeNode[] = [];
  const removedIds: string[] = [];
  for (const node of next) {
    const old = prevMap.get(node.id);
    if (!old) added.push(node);
    else if (JSON.stringify(old) !== JSON.stringify(node)) updated.push(node);
  }
  for (const old of prev) {
    if (!nextIds.has(old.id)) removedIds.push(old.id);
  }
  return { added, updated, removedIds };
}

function createStarterSnapshot(): BoardSnapshot {
  const now = new Date().toISOString();
  return {
    meta: {
      id: DEFAULT_BOARD_ID,
      title: "Starter Wireframe",
      schemaVersion: CURRENT_SCHEMA_VERSION,
      appVersion: "0.1.0",
      createdAt: now,
      updatedAt: now,
    },
    nodes: [],
    snapshots: [],
  };
}

function applyCommand(nodes: ShapeNode[], command: BoardCommand): ShapeNode[] {
  switch (command.type) {
    case "CreateShape":
      return [...nodes, command.node];
    case "CreateShapes":
      return [...nodes, ...command.nodes];
    case "CommitTransform": {
      const byId = new Map<string, ShapeTransform>(
        command.transforms.map((item) => [item.id, item])
      );
      return nodes.map((item) => {
        const next = byId.get(item.id);
        return next
          ? {
              ...item,
              x: next.x,
              y: next.y,
              width: next.width,
              height: next.height,
              rotation: next.rotation,
              name: next.name ?? item.name,
              text: next.text ?? item.text,
            }
          : item;
      });
    }
    case "UpdateProps":
      return nodes.map((item) =>
        item.id === command.id
          ? {
              ...item,
              name: command.patch.name ?? item.name,
              locked: command.patch.locked ?? item.locked,
              visible: command.patch.visible ?? item.visible,
              text: command.patch.text !== undefined ? command.patch.text : item.text,
              assetRef:
                command.patch.assetRef !== undefined ? command.patch.assetRef : item.assetRef,
              style: command.patch.style ? { ...item.style, ...command.patch.style } : item.style,
            }
          : item
      );
    case "DeleteShapes": {
      const targets = new Set(command.ids);
      return nodes.filter((item) => !targets.has(item.id));
    }
    case "ReorderLayer":
      return nodes.map((item) =>
        item.id === command.id ? { ...item, zIndex: command.zIndex } : item
      );
    case "Group": {
      const targets = new Set(command.ids);
      const groupId = command.groupId ?? `group-${Date.now()}`;
      return nodes.map((item) => (targets.has(item.id) ? { ...item, groupId } : item));
    }
    case "Ungroup":
      return nodes.map((item) =>
        item.groupId === command.groupId ? { ...item, groupId: null } : item
      );
  }
}

export class MockAdapter implements BackendAdapter {
  readonly mode = "mock" as const;
  private readonly snapshots = new Map<string, BoardSnapshot>();
  private readonly deltaListeners = new Set<BoardDeltaListener>();
  private readonly ephemeralListeners = new Set<EphemeralListener>();
  private readonly roomStates = new Map<string, RoomShareState>();
  private readonly roomListeners = new Map<string, Set<(state: RoomShareState) => void>>();
  private readonly snapshotPayloads = new Map<string, { nodes: ShapeNode[]; isAuto: boolean }>();
  private readonly undoStacks = new Map<string, ShapeNode[][]>();
  private readonly redoStacks = new Map<string, ShapeNode[][]>();
  private readonly assets = new Map<string, Uint8Array>();

  constructor(initial?: BoardSnapshot | BoardSnapshot[]) {
    if (Array.isArray(initial)) {
      for (const snap of initial) {
        this.snapshots.set(snap.meta.id, snap);
      }
      return;
    }
    const starter = initial ?? createStarterSnapshot();
    this.snapshots.set(starter.meta.id, starter);
  }

  private emitRoomState(boardId: string, state: RoomShareState): void {
    const listeners = this.roomListeners.get(boardId);
    if (!listeners) return;
    for (const listener of listeners) {
      listener(state);
    }
  }

  async listBoards(): Promise<BoardMeta[]> {
    return Array.from(this.snapshots.values()).map((snap) => snap.meta);
  }

  async openBoard(boardId: string): Promise<BoardSnapshot> {
    const existing = this.snapshots.get(boardId);
    if (!existing) {
      throw new Error(`Board not found: ${boardId}`);
    }
    return existing;
  }

  async createBoard(meta: BoardMeta): Promise<BoardSnapshot> {
    const existing = this.snapshots.get(meta.id);
    if (existing) return existing;
    const now = new Date().toISOString();
    const snapshot: BoardSnapshot = {
      meta: {
        ...meta,
        schemaVersion: meta.schemaVersion || CURRENT_SCHEMA_VERSION,
        appVersion: meta.appVersion || "0.1.0",
        createdAt: meta.createdAt || now,
        updatedAt: meta.updatedAt || now,
      },
      nodes: [],
      snapshots: [],
    };
    this.snapshots.set(meta.id, snapshot);
    return snapshot;
  }

  async renameBoard(boardId: string, title: string): Promise<BoardMeta> {
    const existing = await this.openBoard(boardId);
    const otherNames = Array.from(this.snapshots.values())
      .filter((s) => s.meta.id !== boardId)
      .map((s) => s.meta.title);
    const validationError = validateBoardName(title, otherNames);
    if (validationError) {
      throw new Error(validationError);
    }
    const clean = normalizeBoardBaseName(title);
    const nextMeta: BoardMeta = {
      ...existing.meta,
      title: clean,
      updatedAt: new Date().toISOString(),
    };
    this.snapshots.set(boardId, { ...existing, meta: nextMeta });
    return nextMeta;
  }

  private pushUndoState(boardId: string, prevNodes: readonly ShapeNode[]): void {
    const stack = this.undoStacks.get(boardId) ?? [];
    stack.push(cloneNodes(prevNodes));
    if (stack.length > MAX_MOCK_UNDO_STEPS) {
      stack.shift();
    }
    this.undoStacks.set(boardId, stack);
    this.redoStacks.delete(boardId);
  }

  async deleteBoard(boardId: string): Promise<void> {
    this.snapshots.delete(boardId);
    this.roomStates.delete(boardId);
    this.undoStacks.delete(boardId);
    this.redoStacks.delete(boardId);
  }

  async dispatchCommand(boardId: string, command: BoardCommand): Promise<BoardSnapshot> {
    const { updated } = await this.executeCommand(boardId, command);
    return updated;
  }

  async dispatchCommandDelta(boardId: string, command: BoardCommand): Promise<BoardDelta> {
    const { delta } = await this.executeCommand(boardId, command);
    return delta;
  }

  private async executeCommand(
    boardId: string,
    command: BoardCommand
  ): Promise<{ updated: BoardSnapshot; delta: BoardDelta }> {
    const current = await this.openBoard(boardId);
    const nextNodes = applyCommand(current.nodes, command);
    const delta = diffNodes(current.nodes, nextNodes);
    const hasChanges =
      delta.added.length > 0 || delta.updated.length > 0 || delta.removedIds.length > 0;
    if (hasChanges) {
      this.pushUndoState(boardId, current.nodes);
    }
    const updated: BoardSnapshot = {
      ...current,
      meta: {
        ...current.meta,
        updatedAt: new Date().toISOString(),
      },
      nodes: nextNodes,
    };
    this.snapshots.set(boardId, updated);
    if (hasChanges) {
      for (const listener of this.deltaListeners) {
        listener(delta);
      }
    }
    return { updated, delta };
  }

  async subscribeDelta(_boardId: string, listener: BoardDeltaListener): Promise<Unsubscribe> {
    this.deltaListeners.add(listener);
    return () => {
      this.deltaListeners.delete(listener);
    };
  }

  async subscribeEphemeral(_boardId: string, listener: EphemeralListener): Promise<Unsubscribe> {
    this.ephemeralListeners.add(listener);
    return () => {
      this.ephemeralListeners.delete(listener);
    };
  }

  async subscribeRoomState(
    boardId: string,
    listener: (state: RoomShareState) => void
  ): Promise<Unsubscribe> {
    let bucket = this.roomListeners.get(boardId);
    if (!bucket) {
      bucket = new Set();
      this.roomListeners.set(boardId, bucket);
    }
    bucket.add(listener);
    return () => {
      bucket?.delete(listener);
    };
  }

  async exportFsdArchive(boardId: string, _destPath: string): Promise<void> {
    await this.openBoard(boardId);
  }

  async openFsdArchive(archivePath: string): Promise<OpenFsdResult> {
    const trimmed = archivePath.trim();
    if (!trimmed || !/\.fsd$/i.test(trimmed)) {
      throw new Error(INVALID_FSD_MESSAGE);
    }
    const id =
      trimmed
        .split(/[\\/]/)
        .pop()
        ?.replace(/\.fsd$/i, "") || "imported-board";
    const now = new Date().toISOString();
    const snapshot: BoardSnapshot = {
      meta: {
        id,
        title: id,
        schemaVersion: CURRENT_SCHEMA_VERSION,
        appVersion: "0.1.0",
        createdAt: now,
        updatedAt: now,
      },
      nodes: [],
      snapshots: [],
      tabs: [],
      activeTabId: null,
    };
    this.snapshots.set(id, snapshot);
    const role: BoardAccessRole = "can_edit";
    return { snapshot, role, missingAssets: [] };
  }

  async createRoomInvite(boardId: string, displayName?: string): Promise<string> {
    const ownerName = displayName?.trim() || "You";
    const existing = this.roomStates.get(boardId);
    if (existing?.isShared) {
      const updated: RoomShareState = {
        ...existing,
        peers: existing.peers.map((peer) =>
          peer.peerId === "local" ? { ...peer, displayName: ownerName } : peer
        ),
      };
      this.roomStates.set(boardId, updated);
      this.emitRoomState(boardId, updated);
      return updated.joinCode;
    }
    const joinCode = `mock-invite:${boardId}`;
    const state: RoomShareState = {
      joinCode,
      role: "can_edit",
      isShared: true,
      isOwner: true,
      peers: [
        { peerId: "local", displayName: ownerName, role: "can_edit", online: true, isOwner: true },
      ],
    };
    this.roomStates.set(boardId, state);
    this.emitRoomState(boardId, state);
    return joinCode;
  }

  async joinRoom(boardId: string, joinCode: string, displayName?: string): Promise<void> {
    const trimmed = joinCode.trim();
    if (!trimmed) {
      throw new Error("Mã mời không được để trống.");
    }
    const isMockInvite = trimmed.startsWith("mock-invite:");
    let isCompactInvite = false;
    if (!isMockInvite && trimmed.startsWith("fsd-invite:")) {
      const encoded = trimmed.slice("fsd-invite:".length).trim().replace(/=+$/, "");
      if (encoded && /^[A-Za-z0-9_-]+$/.test(encoded) && encoded.length % 4 !== 1) {
        try {
          const base64 = encoded.replace(/-/g, "+").replace(/_/g, "/");
          const binary = atob(base64 + "=".repeat((4 - (base64.length % 4)) % 4));
          isCompactInvite =
            binary.length >= 34 &&
            binary.charCodeAt(0) === 1 &&
            binary.length === 34 + binary.charCodeAt(1) * 32;
        } catch {
          isCompactInvite = false;
        }
      }
    }
    let isJsonInvite = false;
    if (!isMockInvite && !isCompactInvite) {
      try {
        const parsed: unknown = JSON.parse(trimmed);
        isJsonInvite =
          typeof parsed === "object" && parsed !== null && "topic_id" in (parsed as object);
      } catch {
        isJsonInvite = false;
      }
    }
    if (!isMockInvite && !isCompactInvite && !isJsonInvite) {
      throw new Error("Mã mời không hợp lệ. Vui lòng dán đúng mã mời P2P từ chủ phòng.");
    }

    if (!this.snapshots.has(boardId)) {
      const now = new Date().toISOString();
      this.snapshots.set(boardId, {
        meta: {
          id: boardId,
          title: boardId,
          schemaVersion: CURRENT_SCHEMA_VERSION,
          appVersion: "0.1.0",
          createdAt: now,
          updatedAt: now,
        },
        nodes: [],
        snapshots: [],
        tabs: [],
        activeTabId: null,
      });
    }

    const peerName = displayName?.trim() || "You";
    const existing = this.roomStates.get(boardId);
    const otherPeers = existing ? existing.peers.filter((peer) => peer.peerId !== "local") : [];
    const state: RoomShareState = {
      joinCode: trimmed,
      role: "can_view",
      isShared: true,
      isOwner: false,
      peers: [
        ...otherPeers,
        {
          peerId: "local",
          displayName: peerName,
          role: "can_view",
          online: true,
          isOwner: false,
        },
      ],
    };
    this.roomStates.set(boardId, state);
    this.emitRoomState(boardId, state);
  }

  async closeRoom(boardId: string): Promise<RoomShareState> {
    this.roomStates.delete(boardId);
    const state: RoomShareState = {
      joinCode: `fsd-room:${boardId}`,
      role: "can_edit",
      isShared: false,
      isOwner: true,
      peers: [
        { peerId: "local", displayName: "You", role: "can_edit", online: true, isOwner: true },
      ],
    };
    this.emitRoomState(boardId, state);
    return state;
  }

  async addAsset(boardId: string, bytes: Uint8Array, extension: string): Promise<string> {
    const assetRef = `assets/${Date.now().toString(36)}-${bytes.length}.${extension}`;
    this.assets.set(`${boardId}/${assetRef}`, bytes);
    try {
      let binary = "";
      for (const byte of bytes) binary += String.fromCharCode(byte);
      globalThis.localStorage?.setItem(`fsd:asset:${boardId}/${assetRef}`, btoa(binary));
    } catch {
      // Bản web chỉ để phát triển: hết chỗ thì ảnh sống tới khi tải lại trang.
    }
    return assetRef;
  }

  async readAsset(boardId: string, assetRef: string): Promise<Uint8Array | null> {
    const kept = this.assets.get(`${boardId}/${assetRef}`);
    if (kept) return kept;
    const saved = globalThis.localStorage?.getItem(`fsd:asset:${boardId}/${assetRef}`);
    return saved ? Uint8Array.from(atob(saved), (char) => char.charCodeAt(0)) : null;
  }

  async publishCursor(_boardId: string, payload: EphemeralPayload): Promise<void> {
    for (const listener of this.ephemeralListeners) {
      listener(payload);
    }
  }

  // Mặc định mở local là can_edit; đồng bộ RBAC cho phòng chia sẻ trong mock.
  async getRoomShareState(boardId: string): Promise<RoomShareState> {
    const existing = this.roomStates.get(boardId);
    if (existing) return existing;
    return {
      joinCode: `fsd-room:${boardId}`,
      role: "can_edit",
      isShared: false,
      isOwner: true,
      peers: [
        { peerId: "local", displayName: "You", role: "can_edit", online: true, isOwner: true },
      ],
    };
  }

  async setPeerRole(
    boardId: string,
    peerId: string,
    role: BoardAccessRole
  ): Promise<RoomShareState> {
    const current = await this.getRoomShareState(boardId);
    const updated: RoomShareState = {
      ...current,
      peers: current.peers.map((peer) =>
        peer.peerId === peerId
          ? { ...peer, role, online: role === "kicked" ? false : peer.online }
          : peer
      ),
    };
    this.roomStates.set(boardId, updated);
    this.emitRoomState(boardId, updated);
    return updated;
  }

  async kickPeer(boardId: string, peerId: string): Promise<RoomShareState> {
    return this.setPeerRole(boardId, peerId, "kicked");
  }

  async subscribeMergeConflicts(): Promise<Unsubscribe> {
    return () => {};
  }

  async subscribeStorageWarnings(): Promise<Unsubscribe> {
    return () => {};
  }

  async getMergeConflicts(): Promise<NodeConflict[]> {
    return [];
  }

  async resolveMergeConflicts(
    _boardId: string,
    _choices: ConflictResolutionEntry[]
  ): Promise<number> {
    return 0;
  }

  async getStorageWarnings(): Promise<StorageWarning[]> {
    return [];
  }

  async dismissStorageWarning(_boardId: string, _kind: StorageWarningKind): Promise<boolean> {
    return true;
  }

  async listSnapshots(boardId: string): Promise<SnapshotSummary[]> {
    const board = this.snapshots.get(boardId);
    if (!board) return [];
    return board.snapshots
      .map((entry) => {
        const payload = this.snapshotPayloads.get(`${boardId}::${entry.id}`);
        return {
          id: entry.id,
          createdAt: entry.createdAt,
          label: entry.label ?? null,
          nodeCount: payload?.nodes.length ?? 0,
          isAuto: payload?.isAuto ?? !entry.label,
          hasPayload: Boolean(payload),
        };
      })
      .sort((a, b) => b.createdAt.localeCompare(a.createdAt) || b.id.localeCompare(a.id));
  }

  async createSnapshot(
    boardId: string,
    label?: string | null,
    isAuto = false
  ): Promise<SnapshotSummary | null> {
    const board = this.snapshots.get(boardId);
    if (!board) return null;
    const cleanLabel = label?.trim() || null;
    if (cleanLabel && cleanLabel.length > 60) {
      throw new Error("Tên bản snapshot không được vượt quá 60 ký tự.");
    }
    if (isAuto && board.snapshots.length > 0) {
      const latest = board.snapshots[board.snapshots.length - 1];
      const prev = this.snapshotPayloads.get(`${boardId}::${latest.id}`);
      if (prev && JSON.stringify(prev.nodes) === JSON.stringify(board.nodes)) {
        return null;
      }
    }
    const id = `snap-${Date.now()}-${Math.random().toString(36).slice(2, 7)}`;
    const createdAt = new Date().toISOString();
    const clonedNodes = board.nodes.map((node) => ({ ...node, style: { ...node.style } }));
    this.snapshotPayloads.set(`${boardId}::${id}`, { nodes: clonedNodes, isAuto });
    const nextSnaps = [...board.snapshots, { id, createdAt, label: cleanLabel }];
    this.snapshots.set(boardId, { ...board, snapshots: nextSnaps });
    return {
      id,
      createdAt,
      label: cleanLabel,
      nodeCount: clonedNodes.length,
      isAuto,
      hasPayload: true,
    };
  }

  async restoreSnapshot(boardId: string, snapshotId: string): Promise<BoardSnapshot> {
    const board = this.snapshots.get(boardId);
    if (!board) throw new Error("Không tìm thấy board.");
    const payload = this.snapshotPayloads.get(`${boardId}::${snapshotId}`);
    if (!payload) throw new Error("Bản snapshot này chưa có dữ liệu cục bộ để khôi phục.");

    const delta = diffNodes(board.nodes, payload.nodes);
    const hasChanges =
      delta.added.length > 0 || delta.updated.length > 0 || delta.removedIds.length > 0;

    let nextSnaps = board.snapshots;
    if (hasChanges) {
      this.pushUndoState(boardId, board.nodes);
      const backupId = `snap-${Date.now()}-bak`;
      this.snapshotPayloads.set(`${boardId}::${backupId}`, {
        nodes: cloneNodes(board.nodes),
        isAuto: true,
      });
      nextSnaps = [
        ...nextSnaps,
        { id: backupId, createdAt: new Date().toISOString(), label: "Trước khi khôi phục" },
      ];
    }

    const updatedBoard: BoardSnapshot = {
      ...board,
      meta: { ...board.meta, updatedAt: new Date().toISOString() },
      nodes: cloneNodes(payload.nodes),
      snapshots: nextSnaps,
    };
    this.snapshots.set(boardId, updatedBoard);
    if (hasChanges) {
      for (const listener of this.deltaListeners) {
        listener(delta);
      }
    }
    return updatedBoard;
  }

  async deleteSnapshot(boardId: string, snapshotId: string): Promise<void> {
    const board = this.snapshots.get(boardId);
    if (!board) return;
    this.snapshotPayloads.delete(`${boardId}::${snapshotId}`);
    this.snapshots.set(boardId, {
      ...board,
      snapshots: board.snapshots.filter((s) => s.id !== snapshotId),
    });
  }

  async getUndoRedoState(boardId: string): Promise<UndoRedoState> {
    return {
      canUndo: (this.undoStacks.get(boardId)?.length ?? 0) > 0,
      canRedo: (this.redoStacks.get(boardId)?.length ?? 0) > 0,
    };
  }

  async undoBoard(boardId: string): Promise<UndoRedoResult> {
    const board = await this.openBoard(boardId);
    const undoStack = this.undoStacks.get(boardId) ?? [];
    const prevNodes = undoStack.pop();
    if (!prevNodes) {
      return {
        snapshot: board,
        applied: false,
        canUndo: false,
        canRedo: (this.redoStacks.get(boardId)?.length ?? 0) > 0,
      };
    }
    const redoStack = this.redoStacks.get(boardId) ?? [];
    redoStack.push(cloneNodes(board.nodes));
    this.redoStacks.set(boardId, redoStack);
    const delta = diffNodes(board.nodes, prevNodes);
    const updatedBoard: BoardSnapshot = {
      ...board,
      meta: { ...board.meta, updatedAt: new Date().toISOString() },
      nodes: cloneNodes(prevNodes),
    };
    this.snapshots.set(boardId, updatedBoard);
    for (const listener of this.deltaListeners) {
      listener(delta);
    }
    return {
      snapshot: updatedBoard,
      applied: true,
      canUndo: undoStack.length > 0,
      canRedo: redoStack.length > 0,
    };
  }

  async redoBoard(boardId: string): Promise<UndoRedoResult> {
    const board = await this.openBoard(boardId);
    const redoStack = this.redoStacks.get(boardId) ?? [];
    const nextNodes = redoStack.pop();
    if (!nextNodes) {
      return {
        snapshot: board,
        applied: false,
        canUndo: (this.undoStacks.get(boardId)?.length ?? 0) > 0,
        canRedo: false,
      };
    }
    const undoStack = this.undoStacks.get(boardId) ?? [];
    undoStack.push(cloneNodes(board.nodes));
    this.undoStacks.set(boardId, undoStack);
    const delta = diffNodes(board.nodes, nextNodes);
    const updatedBoard: BoardSnapshot = {
      ...board,
      meta: { ...board.meta, updatedAt: new Date().toISOString() },
      nodes: cloneNodes(nextNodes),
    };
    this.snapshots.set(boardId, updatedBoard);
    for (const listener of this.deltaListeners) {
      listener(delta);
    }
    return {
      snapshot: updatedBoard,
      applied: true,
      canUndo: undoStack.length > 0,
      canRedo: redoStack.length > 0,
    };
  }

  async getMcpServerInfo(): Promise<McpServerInfo> {
    const isWindows =
      typeof navigator !== "undefined" && /Win/i.test(navigator.platform || navigator.userAgent);
    const isLinux =
      typeof navigator !== "undefined" && /Linux/i.test(navigator.platform || navigator.userAgent);
    const platform: McpServerInfo["platform"] = isWindows ? "windows" : isLinux ? "linux" : "macos";
    return {
      bridgeActive: false,
      binaryPath:
        platform === "windows"
          ? "C:\\path\\to\\fsd-mcp.exe"
          : "/path/to/src-tauri/target/debug/fsd-mcp",
      binaryExists: false,
      dataRoot:
        platform === "windows"
          ? "%APPDATA%\\com.fsd.app"
          : platform === "linux"
            ? "~/.local/share/com.fsd.app"
            : "~/Library/Application Support/com.fsd.app",
      socketPath: platform === "windows" ? "\\\\.\\pipe\\fsd-mcp" : "/tmp/fsd-mcp/bridge.sock",
      transport: "stdio",
      platform,
    };
  }
}
