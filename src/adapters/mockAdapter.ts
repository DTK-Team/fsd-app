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
} from "@drawteam/contract";
import type {
  BackendAdapter,
  BoardDeltaListener,
  EphemeralListener,
  RoomShareState,
  SnapshotSummary,
  Unsubscribe,
} from "./backendAdapter";

const DEFAULT_BOARD_ID = "board-starter";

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
    const clean = title
      .trim()
      .replace(/\.fsd$/i, "")
      .trim();
    if (!clean) {
      throw new Error("Tên board không được để trống");
    }
    const existing = await this.openBoard(boardId);
    const nextMeta: BoardMeta = {
      ...existing.meta,
      title: clean,
      updatedAt: new Date().toISOString(),
    };
    this.snapshots.set(boardId, { ...existing, meta: nextMeta });
    return nextMeta;
  }

  async deleteBoard(boardId: string): Promise<void> {
    this.snapshots.delete(boardId);
    this.roomStates.delete(boardId);
  }

  async dispatchCommand(boardId: string, command: BoardCommand): Promise<BoardSnapshot> {
    const current = await this.openBoard(boardId);
    const nextNodes = applyCommand(current.nodes, command);
    const updated: BoardSnapshot = {
      ...current,
      meta: {
        ...current.meta,
        updatedAt: new Date().toISOString(),
      },
      nodes: nextNodes,
    };
    this.snapshots.set(boardId, updated);
    const delta: BoardDelta = {
      added: command.type === "CreateShape" ? [command.node] : [],
      updated: command.type === "CreateShape" || command.type === "DeleteShapes" ? [] : nextNodes,
      removedIds: command.type === "DeleteShapes" ? command.ids : [],
    };
    for (const listener of this.deltaListeners) {
      listener(delta);
    }
    return updated;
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
      peers: current.peers.map((peer) => (peer.peerId === peerId ? { ...peer, role } : peer)),
    };
    this.roomStates.set(boardId, updated);
    this.emitRoomState(boardId, updated);
    return updated;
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

  async dismissStorageWarning(
    _boardId: string,
    _kind: StorageWarningKind
  ): Promise<boolean> {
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

    const prevMap = new Map(board.nodes.map((n) => [n.id, n]));
    const nextIds = new Set(payload.nodes.map((n) => n.id));
    const added: ShapeNode[] = [];
    const updated: ShapeNode[] = [];
    const removedIds: string[] = [];
    for (const node of payload.nodes) {
      const old = prevMap.get(node.id);
      if (!old) added.push(node);
      else if (JSON.stringify(old) !== JSON.stringify(node)) updated.push(node);
    }
    for (const old of board.nodes) {
      if (!nextIds.has(old.id)) removedIds.push(old.id);
    }

    let nextSnaps = board.snapshots;
    if (added.length > 0 || updated.length > 0 || removedIds.length > 0) {
      const backupId = `snap-${Date.now()}-bak`;
      this.snapshotPayloads.set(`${boardId}::${backupId}`, {
        nodes: board.nodes.map((node) => ({ ...node, style: { ...node.style } })),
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
      nodes: payload.nodes.map((node) => ({ ...node, style: { ...node.style } })),
      snapshots: nextSnaps,
    };
    this.snapshots.set(boardId, updatedBoard);
    if (added.length > 0 || updated.length > 0 || removedIds.length > 0) {
      const delta: BoardDelta = { added, updated, removedIds };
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
}
