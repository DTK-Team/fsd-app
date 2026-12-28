import {
  SHAPE_KINDS,
  type BoardCommand,
  type BoardDelta,
  type BoardMeta,
  type BoardSnapshot,
  type OpenFsdResult,
} from "@fsd/contract";
import { MockAdapter } from "../../adapters/mockAdapter";
import type {
  BackendAdapter,
  BoardDeltaListener,
  EphemeralListener,
  RoomShareState,
  Unsubscribe,
} from "../../adapters/backendAdapter";
import type { BoardAccessRole } from "@fsd/contract";

const STORAGE_KEY = "fsd.dev.board-snapshot";
const BOARDS_STORAGE_KEY = "fsd.dev.boards";

const isRecord = (value: unknown): value is Record<string, unknown> =>
  typeof value === "object" && value !== null;

const isFiniteNumber = (value: unknown): value is number =>
  typeof value === "number" && Number.isFinite(value);

/** Kiểm tra các trường mà canvas đọc khi vẽ; dữ liệu thiếu thì bỏ cả board đã lưu. */
function isValidNode(value: unknown): boolean {
  if (!isRecord(value)) return false;
  return (
    typeof value.id === "string" &&
    value.id !== "" &&
    (SHAPE_KINDS as readonly unknown[]).includes(value.kind) &&
    isFiniteNumber(value.x) &&
    isFiniteNumber(value.y) &&
    isFiniteNumber(value.width) &&
    isFiniteNumber(value.height) &&
    isFiniteNumber(value.rotation) &&
    isFiniteNumber(value.zIndex) &&
    isRecord(value.style)
  );
}

function isSnapshot(value: unknown): value is BoardSnapshot {
  if (!isRecord(value) || !isRecord(value.meta)) return false;
  return (
    typeof value.meta.id === "string" &&
    isFiniteNumber(value.meta.schemaVersion) &&
    Array.isArray(value.nodes) &&
    value.nodes.every(isValidNode) &&
    Array.isArray(value.snapshots)
  );
}

function loadSnapshots(): BoardSnapshot[] | undefined {
  try {
    const rawList = localStorage.getItem(BOARDS_STORAGE_KEY);
    if (rawList !== null) {
      const parsed: unknown = JSON.parse(rawList);
      if (Array.isArray(parsed)) {
        return parsed.filter(isSnapshot);
      }
    }
    const rawLegacy = localStorage.getItem(STORAGE_KEY);
    if (rawLegacy) {
      const parsed: unknown = JSON.parse(rawLegacy);
      if (isSnapshot(parsed)) return [parsed];
    }
    return undefined;
  } catch {
    return undefined;
  }
}

function saveSnapshotsMap(snapshots: Map<string, BoardSnapshot>): void {
  try {
    localStorage.setItem(BOARDS_STORAGE_KEY, JSON.stringify(Array.from(snapshots.values())));
  } catch {
    // Hết dung lượng/bị chặn: bỏ qua, board vẫn chạy trong bộ nhớ.
  }
}

/**
 * Chỉ để dev: bọc MockAdapter (in-memory) và lưu toàn bộ board vào localStorage để F5 không mất dữ liệu.
 * TODO(DRA-4): bỏ khi MockAdapter của DRA-2 có localStorage/BroadcastChannel như HLD mô tả.
 */
export class PersistedMockAdapter implements BackendAdapter {
  readonly mode = "mock" as const;
  private readonly inner: MockAdapter;
  private readonly cache = new Map<string, BoardSnapshot>();

  constructor() {
    const initial = loadSnapshots() ?? [];
    for (const snap of initial) {
      this.cache.set(snap.meta.id, snap);
    }
    this.inner = new MockAdapter(initial);
  }

  addAsset(boardId: string, bytes: Uint8Array, extension: string): Promise<string> {
    return this.inner.addAsset(boardId, bytes, extension);
  }

  readAsset(boardId: string, assetRef: string): Promise<Uint8Array | null> {
    return this.inner.readAsset(boardId, assetRef);
  }

  private remember(snapshot: BoardSnapshot): void {
    this.cache.set(snapshot.meta.id, snapshot);
    saveSnapshotsMap(this.cache);
  }

  listBoards(): Promise<BoardMeta[]> {
    return this.inner.listBoards();
  }

  openBoard(boardId: string): Promise<BoardSnapshot> {
    return this.inner.openBoard(boardId);
  }

  async createBoard(meta: BoardMeta): Promise<BoardSnapshot> {
    const snapshot = await this.inner.createBoard(meta);
    this.remember(snapshot);
    return snapshot;
  }

  async renameBoard(boardId: string, title: string): Promise<BoardMeta> {
    const meta = await this.inner.renameBoard(boardId, title);
    const snapshot = await this.inner.openBoard(boardId);
    this.remember(snapshot);
    return meta;
  }

  async deleteBoard(boardId: string): Promise<void> {
    await this.inner.deleteBoard(boardId);
    this.cache.delete(boardId);
    saveSnapshotsMap(this.cache);
    try {
      const rawLegacy = localStorage.getItem(STORAGE_KEY);
      if (rawLegacy) {
        const parsed: unknown = JSON.parse(rawLegacy);
        if (isSnapshot(parsed) && parsed.meta.id === boardId) {
          localStorage.removeItem(STORAGE_KEY);
        }
      }
    } catch {
      // Bỏ qua khi localStorage bị chặn.
    }
  }

  async dispatchCommand(boardId: string, command: BoardCommand): Promise<BoardSnapshot> {
    const snapshot = await this.inner.dispatchCommand(boardId, command);
    this.remember(snapshot);
    return snapshot;
  }

  async dispatchCommandDelta(boardId: string, command: BoardCommand): Promise<BoardDelta> {
    const delta = await this.inner.dispatchCommandDelta(boardId, command);
    this.remember(await this.inner.openBoard(boardId));
    return delta;
  }

  exportFsdArchive(boardId: string, destPath: string): Promise<void> {
    return this.inner.exportFsdArchive(boardId, destPath);
  }

  async openFsdArchive(archivePath: string): Promise<OpenFsdResult> {
    // MockAdapter luôn trả board rỗng: board đã có thì giữ nguyên, kẻo mở lại là mất hết khối.
    const id = /([^\\/]+)\.fsd$/i.exec(archivePath.trim())?.[1];
    const known = (await this.inner.listBoards()).some((board) => board.id === id);
    if (id && known) {
      const snapshot = await this.inner.openBoard(id);
      return { snapshot, role: "can_edit", missingAssets: [] };
    }
    const result = await this.inner.openFsdArchive(archivePath);
    this.remember(result.snapshot);
    return result;
  }

  subscribeDelta(boardId: string, listener: BoardDeltaListener): Promise<Unsubscribe> {
    return this.inner.subscribeDelta(boardId, listener);
  }

  subscribeEphemeral(boardId: string, listener: EphemeralListener): Promise<Unsubscribe> {
    return this.inner.subscribeEphemeral(boardId, listener);
  }

  subscribeRoomState(
    boardId: string,
    listener: (state: RoomShareState) => void
  ): Promise<Unsubscribe> {
    return this.inner.subscribeRoomState(boardId, listener);
  }

  createRoomInvite(boardId: string, displayName?: string): Promise<string> {
    return this.inner.createRoomInvite(boardId, displayName);
  }

  async joinRoom(boardId: string, joinCode: string, displayName?: string): Promise<void> {
    await this.inner.joinRoom(boardId, joinCode, displayName);
    const snapshot = await this.inner.openBoard(boardId);
    this.remember(snapshot);
  }

  closeRoom(boardId: string): Promise<RoomShareState> {
    return this.inner.closeRoom(boardId);
  }

  getRoomShareState(boardId: string): Promise<RoomShareState> {
    return this.inner.getRoomShareState(boardId);
  }

  setPeerRole(boardId: string, peerId: string, role: BoardAccessRole): Promise<RoomShareState> {
    return this.inner.setPeerRole(boardId, peerId, role);
  }

  kickPeer(boardId: string, peerId: string): Promise<RoomShareState> {
    return this.inner.kickPeer(boardId, peerId);
  }
}
