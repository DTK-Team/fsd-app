import type { BoardCommand, BoardMeta, BoardSnapshot } from "@drawteam/contract";
import { MockAdapter } from "../../adapters/mockAdapter";
import type {
  BackendAdapter,
  BoardDeltaListener,
  EphemeralListener,
  Unsubscribe,
} from "../../adapters/backendAdapter";

const STORAGE_KEY = "fsd.dev.board-snapshot";

function isSnapshot(value: unknown): value is BoardSnapshot {
  const candidate = value as Partial<BoardSnapshot> | null;
  return (
    typeof candidate?.meta?.id === "string" &&
    Array.isArray(candidate.nodes) &&
    Array.isArray(candidate.snapshots)
  );
}

function loadSnapshot(): BoardSnapshot | undefined {
  try {
    const raw = localStorage.getItem(STORAGE_KEY);
    const parsed: unknown = raw ? JSON.parse(raw) : null;
    return isSnapshot(parsed) ? parsed : undefined;
  } catch {
    return undefined; // dữ liệu hỏng hoặc localStorage bị chặn: bắt đầu từ board trống
  }
}

function saveSnapshot(snapshot: BoardSnapshot) {
  try {
    localStorage.setItem(STORAGE_KEY, JSON.stringify(snapshot));
  } catch {
    // Hết dung lượng/bị chặn: bỏ qua, board vẫn chạy trong bộ nhớ.
  }
}

/**
 * Chỉ để dev: bọc MockAdapter (in-memory) và lưu board vào localStorage để F5 không mất dữ liệu.
 * TODO(DRA-4): bỏ khi MockAdapter của DRA-2 có localStorage/BroadcastChannel như HLD mô tả.
 */
export class PersistedMockAdapter implements BackendAdapter {
  readonly mode = "mock" as const;
  private readonly inner = new MockAdapter(loadSnapshot());

  listBoards(): Promise<BoardMeta[]> {
    return this.inner.listBoards();
  }

  openBoard(boardId: string): Promise<BoardSnapshot> {
    return this.inner.openBoard(boardId);
  }

  async dispatchCommand(boardId: string, command: BoardCommand): Promise<BoardSnapshot> {
    const snapshot = await this.inner.dispatchCommand(boardId, command);
    saveSnapshot(snapshot);
    return snapshot;
  }

  subscribeDelta(boardId: string, listener: BoardDeltaListener): Promise<Unsubscribe> {
    return this.inner.subscribeDelta(boardId, listener);
  }

  subscribeEphemeral(boardId: string, listener: EphemeralListener): Promise<Unsubscribe> {
    return this.inner.subscribeEphemeral(boardId, listener);
  }
}
