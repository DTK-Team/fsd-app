import {
  CURRENT_SCHEMA_VERSION,
  type BoardCommand,
  type BoardMeta,
  type BoardSnapshot,
} from "@drawteam/contract";
import { MockAdapter } from "../../adapters/mockAdapter";
import type {
  BackendAdapter,
  BoardDeltaListener,
  EphemeralListener,
  Unsubscribe,
} from "../../adapters/backendAdapter";
import { APP_VERSION } from "../format";

const BOARDS_STORAGE_KEY = "fsd.dev.boards";
const LEGACY_STORAGE_KEY = "fsd.dev.board-snapshot";

function isSnapshot(value: unknown): value is BoardSnapshot {
  const candidate = value as Partial<BoardSnapshot> | null;
  return (
    typeof candidate?.meta?.id === "string" &&
    Array.isArray(candidate.nodes) &&
    Array.isArray(candidate.snapshots)
  );
}

function loadSnapshots(): BoardSnapshot[] {
  try {
    const rawList = localStorage.getItem(BOARDS_STORAGE_KEY);
    if (rawList) {
      const parsed: unknown = JSON.parse(rawList);
      if (Array.isArray(parsed)) {
        const valid = parsed.filter(isSnapshot);
        if (valid.length > 0) return valid;
      }
    }
    const legacyRaw = localStorage.getItem(LEGACY_STORAGE_KEY);
    if (legacyRaw) {
      const parsed: unknown = JSON.parse(legacyRaw);
      if (isSnapshot(parsed)) return [parsed];
    }
    return [];
  } catch (err: unknown) {
    console.warn("[PersistedMockAdapter] Không đọc được localStorage, dùng board mặc định.", err);
    return [];
  }
}

function saveSnapshots(snapshots: BoardSnapshot[]): void {
  try {
    localStorage.setItem(BOARDS_STORAGE_KEY, JSON.stringify(snapshots));
  } catch (err: unknown) {
    console.warn("[PersistedMockAdapter] Không ghi được localStorage.", err);
  }
}

/**
 * Adapter dev bọc MockAdapter (in-memory) với hỗ trợ nhiều Board lưu trong localStorage.
 * TODO(DRA-10): thay thế khi Rust local-first storage (.fsd ZIP) hoàn tất.
 */
export class PersistedMockAdapter implements BackendAdapter {
  readonly mode = "mock" as const;
  private readonly boards = new Map<string, MockAdapter>();
  private readonly snapshots = new Map<string, BoardSnapshot>();

  constructor() {
    const restored = loadSnapshots();
    if (restored.length === 0) {
      const starterAdapter = new MockAdapter();
      void starterAdapter
        .openBoard("board-starter")
        .then((snap) => {
          this.boards.set(snap.meta.id, starterAdapter);
          this.snapshots.set(snap.meta.id, snap);
          this.persistAll();
        })
        .catch((err: unknown) => {
          console.warn("[PersistedMockAdapter] Không khởi tạo được board mặc định.", err);
        });
      this.boards.set("board-starter", starterAdapter);
    } else {
      for (const snap of restored) {
        this.boards.set(snap.meta.id, new MockAdapter(snap));
        this.snapshots.set(snap.meta.id, snap);
      }
    }
  }

  private persistAll(): void {
    saveSnapshots(Array.from(this.snapshots.values()));
  }

  private adapterOf(boardId: string): MockAdapter {
    const found = this.boards.get(boardId);
    if (!found) {
      throw new Error(`Không tìm thấy board: ${boardId}`);
    }
    return found;
  }

  async listBoards(): Promise<BoardMeta[]> {
    const metas = await Promise.all(
      Array.from(this.boards.entries()).map(async ([id, inner]) => {
        const cached = this.snapshots.get(id);
        if (cached) return [cached.meta];
        return inner.listBoards();
      })
    );
    return metas
      .flat()
      .sort((a, b) => new Date(b.updatedAt).getTime() - new Date(a.updatedAt).getTime());
  }

  async openBoard(boardId: string): Promise<BoardSnapshot> {
    const snap = await this.adapterOf(boardId).openBoard(boardId);
    this.snapshots.set(boardId, snap);
    return snap;
  }

  async dispatchCommand(boardId: string, command: BoardCommand): Promise<BoardSnapshot> {
    const snapshot = await this.adapterOf(boardId).dispatchCommand(boardId, command);
    this.snapshots.set(boardId, snapshot);
    this.persistAll();
    return snapshot;
  }

  subscribeDelta(boardId: string, listener: BoardDeltaListener): Promise<Unsubscribe> {
    return this.adapterOf(boardId).subscribeDelta(boardId, listener);
  }

  subscribeEphemeral(boardId: string, listener: EphemeralListener): Promise<Unsubscribe> {
    return this.adapterOf(boardId).subscribeEphemeral(boardId, listener);
  }

  async createBoard(title: string): Promise<BoardMeta> {
    const now = new Date().toISOString();
    const id = `board-${crypto.randomUUID().slice(0, 8)}`;
    const snapshot: BoardSnapshot = {
      meta: {
        id,
        title: title.trim(),
        schemaVersion: CURRENT_SCHEMA_VERSION,
        appVersion: APP_VERSION,
        createdAt: now,
        updatedAt: now,
      },
      nodes: [],
      snapshots: [],
    };
    this.boards.set(id, new MockAdapter(snapshot));
    this.snapshots.set(id, snapshot);
    this.persistAll();
    return snapshot.meta;
  }

  async saveBoard(boardId: string): Promise<BoardMeta> {
    const current = await this.openBoard(boardId);
    const updated: BoardSnapshot = {
      ...current,
      meta: {
        ...current.meta,
        updatedAt: new Date().toISOString(),
      },
    };
    this.snapshots.set(boardId, updated);
    this.persistAll();
    return updated.meta;
  }
}

export function isPersistedMockAdapter(adapter: BackendAdapter): adapter is PersistedMockAdapter {
  return adapter instanceof PersistedMockAdapter;
}
