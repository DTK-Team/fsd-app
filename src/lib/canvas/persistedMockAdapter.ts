import {
  SHAPE_KINDS,
  type BoardCommand,
  type BoardMeta,
  type BoardSnapshot,
  type OpenFsdResult,
} from "@drawteam/contract";
import { MockAdapter } from "../../adapters/mockAdapter";
import type {
  BackendAdapter,
  BoardDeltaListener,
  EphemeralListener,
  Unsubscribe,
} from "../../adapters/backendAdapter";

const STORAGE_KEY = "fsd.dev.board-snapshot";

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
    saveSnapshot(result.snapshot);
    return result;
  }

  subscribeDelta(boardId: string, listener: BoardDeltaListener): Promise<Unsubscribe> {
    return this.inner.subscribeDelta(boardId, listener);
  }

  subscribeEphemeral(boardId: string, listener: EphemeralListener): Promise<Unsubscribe> {
    return this.inner.subscribeEphemeral(boardId, listener);
  }
}
