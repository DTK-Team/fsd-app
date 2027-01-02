import type {
  BoardAccessRole,
  BoardCommand,
  BoardDelta,
  BoardMeta,
  BoardSnapshot,
  ConflictResolutionEntry,
  EphemeralPayload,
  ExportPngFile,
  NodeConflict,
  OpenFsdResult,
  StorageWarning,
  StorageWarningKind,
} from "@fsd/contract";

export type EphemeralEvent = EphemeralPayload & { sheetId?: string | null };
export type BoardDeltaListener = (delta: BoardDelta) => void;
export type EphemeralListener = (payload: EphemeralEvent) => void;
export type FileMenuAction =
  | "new"
  | "open"
  | "save"
  | "save_as"
  | "export"
  | "close"
  | "mcp"
  | "shortcuts"
  | "toggle_theme"
  | "toggle_grid"
  | "toggle_ruler"
  | "toggle_quickbar"
  | "toggle_minimap"
  | "locale_vi"
  | "locale_en";

export interface McpServerInfo {
  bridgeActive: boolean;
  binaryPath: string;
  binaryExists: boolean;
  dataRoot: string;
  socketPath: string;
  transport: "stdio";
  platform: "macos" | "windows" | "linux";
}
export interface FileDropEvent {
  kind: "enter" | "drop" | "leave";
  paths: string[];
}
export type Unsubscribe = () => void;

export interface FsdSyncEvent {
  boardId: string;
  path: string;
  ok: boolean;
  error?: string;
  title?: string;
  renamedFromFinder?: boolean;
}

export interface RoomTabMeta {
  id: string;
  title: string;
  order: number;
}

export interface RoomPeerPresence {
  peerId: string;
  displayName: string;
  role: BoardAccessRole;
  online: boolean;
  isOwner?: boolean;
}

export interface MergeConflictsResolvedEvent {
  resolvedCount: number;
  resolvedBy: string;
  resolverName: string;
  resolvedByIsLocal: boolean;
  concurrent: boolean;
}

export interface RoomShareState {
  joinCode: string;
  role: BoardAccessRole;
  peers: RoomPeerPresence[];
  isShared?: boolean;
  isOwner?: boolean;
  boardTitle?: string;
  tabs?: RoomTabMeta[];
  connectedPeerCount?: number;
}

export interface BackendAdapter {
  /** Lưu tệp ảnh vào board; trả về `assetRef` dạng `assets/<tên>`. */
  addAsset(boardId: string, bytes: Uint8Array, extension: string): Promise<string>;
  /** `null` khi máy này không có tệp. */
  readAsset(boardId: string, assetRef: string): Promise<Uint8Array | null>;
  readonly mode: "tauri" | "mock";
  listBoards(): Promise<BoardMeta[]>;
  openBoard(boardId: string): Promise<BoardSnapshot>;
  createBoard?(meta: BoardMeta): Promise<BoardSnapshot>;
  renameBoard?(boardId: string, title: string): Promise<BoardMeta>;
  deleteBoard?(boardId: string): Promise<void>;
  dispatchCommand(boardId: string, command: BoardCommand): Promise<BoardSnapshot>;
  dispatchCommandDelta?(boardId: string, command: BoardCommand): Promise<BoardDelta>;
  subscribeDelta(boardId: string, listener: BoardDeltaListener): Promise<Unsubscribe>;
  subscribeEphemeral(boardId: string, listener: EphemeralListener): Promise<Unsubscribe>;
  subscribeRoomState?(
    boardId: string,
    listener: (state: RoomShareState) => void
  ): Promise<Unsubscribe>;
  subscribeFsdSync?(boardId: string, listener: (event: FsdSyncEvent) => void): Promise<Unsubscribe>;
  subscribeFileMenu?(listener: (action: FileMenuAction) => void): Promise<Unsubscribe>;
  subscribeFileDrop?(listener: (event: FileDropEvent) => void): Promise<Unsubscribe>;
  subscribeMergeConflicts?(
    boardId: string,
    listener: (conflicts: NodeConflict[]) => void
  ): Promise<Unsubscribe>;
  subscribeMergeConflictsResolved?(
    boardId: string,
    listener: (event: MergeConflictsResolvedEvent) => void
  ): Promise<Unsubscribe>;
  subscribeStorageWarnings?(listener: (warnings: StorageWarning[]) => void): Promise<Unsubscribe>;
  subscribeSnapshots?(
    boardId: string,
    listener: (items: SnapshotSummary[]) => void
  ): Promise<Unsubscribe>;
  /** Phát khi một ảnh P2P (`hash` BLAKE3) vừa tải xong vào `FsStore` để FE tải lại. */
  subscribeAssetReady?(boardId: string, listener: (hash: string) => void): Promise<Unsubscribe>;
  getLinkedFsdPath?(boardId: string): Promise<string | null>;
  pickSaveFsdPath?(defaultName: string, boardId?: string): Promise<string | null>;
  pickOpenFsdPath?(): Promise<string | null>;
  exportFsdArchive?(boardId: string, destPath: string): Promise<void>;
  openFsdArchive?(archivePath: string): Promise<OpenFsdResult>;
  pickSavePngPath?(defaultName: string, dialogTitle?: string): Promise<string | null>;
  pickExportFolder?(dialogTitle?: string): Promise<string | null>;
  savePngFile?(destPath: string, bytes: number[]): Promise<string>;
  savePngBatch?(folderPath: string, files: ExportPngFile[]): Promise<string[]>;
  saveBoardSnapshot?(boardId: string): Promise<void>;
  syncLocaleMenu?(locale: "vi" | "en"): Promise<void>;
  createRoomInvite?(boardId: string, displayName?: string, tabs?: RoomTabMeta[]): Promise<string>;
  joinRoom?(
    boardId: string,
    joinCode: string,
    displayName?: string,
    useRemoteTitle?: boolean
  ): Promise<void>;
  syncRoomTabs?(boardId: string, tabs: RoomTabMeta[]): Promise<void>;
  closeRoom?(boardId: string): Promise<RoomShareState>;
  publishCursor?(boardId: string, payload: EphemeralEvent): Promise<void>;
  getRoomShareState?(boardId: string): Promise<RoomShareState>;
  setRoomActive?(boardId: string, active: boolean, displayName?: string): Promise<void>;
  setPeerRole?(boardId: string, peerId: string, role: BoardAccessRole): Promise<RoomShareState>;
  kickPeer?(boardId: string, peerId: string): Promise<RoomShareState>;
  getMergeConflicts?(boardId: string): Promise<NodeConflict[]>;
  resolveMergeConflicts?(boardId: string, choices: ConflictResolutionEntry[]): Promise<number>;
  getStorageWarnings?(): Promise<StorageWarning[]>;
  dismissStorageWarning?(boardId: string, kind: StorageWarningKind): Promise<boolean>;
  listSnapshots?(boardId: string): Promise<SnapshotSummary[]>;
  createSnapshot?(
    boardId: string,
    label?: string | null,
    isAuto?: boolean
  ): Promise<SnapshotSummary | null>;
  restoreSnapshot?(boardId: string, snapshotId: string): Promise<BoardSnapshot>;
  deleteSnapshot?(boardId: string, snapshotId: string): Promise<void>;
  getUndoRedoState?(boardId: string): Promise<UndoRedoState>;
  undoBoard?(boardId: string): Promise<UndoRedoResult>;
  redoBoard?(boardId: string): Promise<UndoRedoResult>;
  getMcpServerInfo?(): Promise<McpServerInfo>;
}

export interface UndoRedoState {
  canUndo: boolean;
  canRedo: boolean;
}

export interface UndoRedoResult {
  snapshot: BoardSnapshot;
  applied: boolean;
  canUndo: boolean;
  canRedo: boolean;
}

export interface SnapshotSummary {
  id: string;
  createdAt: string;
  label: string | null;
  nodeCount: number;
  isAuto: boolean;
  hasPayload: boolean;
}
