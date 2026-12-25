import type {
  BoardAccessRole,
  BoardCommand,
  BoardDelta,
  BoardMeta,
  BoardSnapshot,
  EphemeralPayload,
  OpenFsdResult,
} from "@drawteam/contract";

export type BoardDeltaListener = (delta: BoardDelta) => void;
export type EphemeralListener = (payload: EphemeralPayload) => void;
export type FileMenuAction = "new" | "open" | "save" | "close";
export type Unsubscribe = () => void;

export interface RoomPeerPresence {
  peerId: string;
  displayName: string;
  role: BoardAccessRole;
  online: boolean;
}

export interface RoomShareState {
  joinCode: string;
  role: BoardAccessRole;
  peers: RoomPeerPresence[];
  isShared?: boolean;
  boardTitle?: string;
}

export interface BackendAdapter {
  readonly mode: "tauri" | "mock";
  listBoards(): Promise<BoardMeta[]>;
  openBoard(boardId: string): Promise<BoardSnapshot>;
  createBoard?(meta: BoardMeta): Promise<BoardSnapshot>;
  renameBoard?(boardId: string, title: string): Promise<BoardMeta>;
  deleteBoard?(boardId: string): Promise<void>;
  dispatchCommand(boardId: string, command: BoardCommand): Promise<BoardSnapshot>;
  subscribeDelta(boardId: string, listener: BoardDeltaListener): Promise<Unsubscribe>;
  subscribeEphemeral(boardId: string, listener: EphemeralListener): Promise<Unsubscribe>;
  subscribeRoomState?(
    boardId: string,
    listener: (state: RoomShareState) => void
  ): Promise<Unsubscribe>;
  subscribeFileMenu?(listener: (action: FileMenuAction) => void): Promise<Unsubscribe>;
  exportFsdArchive?(boardId: string, destPath: string): Promise<void>;
  openFsdArchive?(archivePath: string): Promise<OpenFsdResult>;
  saveBoardSnapshot?(boardId: string): Promise<void>;
  createRoomInvite?(boardId: string, displayName?: string): Promise<string>;
  joinRoom?(
    boardId: string,
    joinCode: string,
    displayName?: string,
    useRemoteTitle?: boolean
  ): Promise<void>;
  closeRoom?(boardId: string): Promise<RoomShareState>;
  publishCursor?(boardId: string, payload: EphemeralPayload): Promise<void>;
  getRoomShareState?(boardId: string): Promise<RoomShareState>;
  setPeerRole?(boardId: string, peerId: string, role: BoardAccessRole): Promise<RoomShareState>;
}
