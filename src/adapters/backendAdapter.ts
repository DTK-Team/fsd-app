import type {
  BoardCommand,
  BoardDelta,
  BoardMeta,
  BoardSnapshot,
  EphemeralPayload,
} from "@drawteam/contract";

export type BoardDeltaListener = (delta: BoardDelta) => void;
export type EphemeralListener = (payload: EphemeralPayload) => void;
export type Unsubscribe = () => void;

export interface BackendAdapter {
  readonly mode: "tauri" | "mock";
  listBoards(): Promise<BoardMeta[]>;
  openBoard(boardId: string): Promise<BoardSnapshot>;
  dispatchCommand(boardId: string, command: BoardCommand): Promise<BoardSnapshot>;
  subscribeDelta(boardId: string, listener: BoardDeltaListener): Promise<Unsubscribe>;
  subscribeEphemeral(boardId: string, listener: EphemeralListener): Promise<Unsubscribe>;
}
