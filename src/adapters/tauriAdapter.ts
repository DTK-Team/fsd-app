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
import type {
  BackendAdapter,
  BoardDeltaListener,
  EphemeralListener,
  FileDropEvent,
  FileMenuAction,
  FsdSyncEvent,
  McpServerInfo,
  MergeConflictsResolvedEvent,
  RoomShareState,
  RoomTabMeta,
  SnapshotSummary,
  UndoRedoResult,
  UndoRedoState,
  Unsubscribe,
} from "./backendAdapter";

interface TauriInternals {
  invoke?: <T>(cmd: string, args?: Record<string, unknown>) => Promise<T>;
  transformCallback?: (callback: (data: unknown) => void, once?: boolean) => number;
}

interface TauriEventPayload<T> {
  payload: T;
}

function getTauriInvoke(): NonNullable<TauriInternals["invoke"]> {
  const internals = (globalThis as { __TAURI_INTERNALS__?: TauriInternals }).__TAURI_INTERNALS__;
  if (!internals?.invoke) {
    throw new Error("Tauri IPC runtime is unavailable; use MockAdapter in browser/test mode.");
  }
  return internals.invoke;
}

async function listenTauriEvent<T>(
  eventName: string,
  handler: (value: T) => void
): Promise<Unsubscribe> {
  const internals = (globalThis as { __TAURI_INTERNALS__?: TauriInternals }).__TAURI_INTERNALS__;
  if (!internals?.invoke || !internals.transformCallback) {
    throw new Error("Tauri event bridge is unavailable.");
  }
  const callbackId = internals.transformCallback((raw: unknown) => {
    const wrapped = raw as TauriEventPayload<T>;
    if (wrapped && "payload" in wrapped) {
      handler(wrapped.payload);
    }
  });
  const unlistenId = await internals.invoke<number>("plugin:event|listen", {
    event: eventName,
    handler: callbackId,
    target: { kind: "Any" },
  });
  return () => {
    void internals.invoke?.("plugin:event|unlisten", {
      event: eventName,
      eventId: unlistenId,
    });
  };
}

export class TauriAdapter implements BackendAdapter {
  readonly mode = "tauri" as const;

  async listBoards(): Promise<BoardMeta[]> {
    return getTauriInvoke()<BoardMeta[]>("list_boards");
  }

  async openBoard(boardId: string): Promise<BoardSnapshot> {
    return getTauriInvoke()<BoardSnapshot>("open_board", { boardId });
  }

  async createBoard(meta: BoardMeta): Promise<BoardSnapshot> {
    const snapshot = await this.openBoard(meta.id);
    const cleanTitle = meta.title
      .trim()
      .replace(/\.fsd$/i, "")
      .trim();
    if (!cleanTitle || snapshot.meta.title === cleanTitle) {
      return snapshot;
    }
    const updatedMeta = await this.renameBoard(meta.id, cleanTitle);
    return { ...snapshot, meta: updatedMeta };
  }

  async renameBoard(boardId: string, title: string): Promise<BoardMeta> {
    return getTauriInvoke()<BoardMeta>("rename_board", { boardId, title });
  }

  async deleteBoard(boardId: string): Promise<void> {
    await getTauriInvoke()<void>("delete_board", { boardId });
  }

  async dispatchCommand(boardId: string, command: BoardCommand): Promise<BoardSnapshot> {
    return getTauriInvoke()<BoardSnapshot>("dispatch_command", { boardId, command });
  }

  async dispatchCommandDelta(boardId: string, command: BoardCommand): Promise<BoardDelta> {
    return getTauriInvoke()<BoardDelta>("dispatch_command_delta", { boardId, command });
  }

  async subscribeDelta(boardId: string, listener: BoardDeltaListener): Promise<Unsubscribe> {
    return listenTauriEvent<BoardDelta>(`fsd://board/${boardId}/delta`, listener);
  }

  async subscribeEphemeral(boardId: string, listener: EphemeralListener): Promise<Unsubscribe> {
    return listenTauriEvent<EphemeralPayload>(`fsd://board/${boardId}/ephemeral`, listener);
  }

  async subscribeRoomState(
    boardId: string,
    listener: (state: RoomShareState) => void
  ): Promise<Unsubscribe> {
    return listenTauriEvent<RoomShareState>(`fsd://board/${boardId}/peers`, listener);
  }

  async subscribeFsdSync(
    boardId: string,
    listener: (event: FsdSyncEvent) => void
  ): Promise<Unsubscribe> {
    return listenTauriEvent<FsdSyncEvent>(`fsd://board/${boardId}/fsd-sync`, listener);
  }

  async subscribeFileMenu(listener: (action: FileMenuAction) => void): Promise<Unsubscribe> {
    return listenTauriEvent<FileMenuAction>("fsd://menu/file", listener);
  }

  async subscribeFileDrop(listener: (event: FileDropEvent) => void): Promise<Unsubscribe> {
    return listenTauriEvent<FileDropEvent>("fsd://file-drop", listener);
  }

  async subscribeAssetReady(
    boardId: string,
    listener: (hash: string) => void
  ): Promise<Unsubscribe> {
    return listenTauriEvent<string>(`fsd://board/${boardId}/asset-ready`, listener);
  }

  async getLinkedFsdPath(boardId: string): Promise<string | null> {
    return getTauriInvoke()<string | null>("get_linked_fsd_path", { boardId });
  }

  async pickSaveFsdPath(defaultName: string, boardId?: string): Promise<string | null> {
    return getTauriInvoke()<string | null>("pick_save_fsd_path", {
      defaultName,
      boardId: boardId ?? null,
    });
  }

  async pickOpenFsdPath(): Promise<string | null> {
    return getTauriInvoke()<string | null>("pick_open_fsd_path");
  }

  async exportFsdArchive(boardId: string, destPath: string): Promise<void> {
    await getTauriInvoke()<void>("export_fsd_archive", { boardId, destPath });
  }

  async openFsdArchive(archivePath: string): Promise<OpenFsdResult> {
    return getTauriInvoke()<OpenFsdResult>("open_fsd_archive", { archivePath });
  }

  async pickSavePngPath(defaultName: string, dialogTitle?: string): Promise<string | null> {
    return getTauriInvoke()<string | null>("pick_save_png_path", {
      defaultName,
      dialogTitle: dialogTitle ?? null,
    });
  }

  async pickExportFolder(dialogTitle?: string): Promise<string | null> {
    return getTauriInvoke()<string | null>("pick_export_folder", {
      dialogTitle: dialogTitle ?? null,
    });
  }

  async savePngFile(destPath: string, bytes: number[]): Promise<string> {
    return getTauriInvoke()<string>("save_png_file", { destPath, bytes });
  }

  async savePngBatch(folderPath: string, files: ExportPngFile[]): Promise<string[]> {
    return getTauriInvoke()<string[]>("save_png_batch", { folderPath, files });
  }

  async createRoomInvite(
    boardId: string,
    displayName?: string,
    tabs?: RoomTabMeta[]
  ): Promise<string> {
    return getTauriInvoke()<string>("create_p2p_invite", {
      boardId,
      displayName: displayName?.trim() || null,
      tabs: tabs ?? null,
    });
  }

  async joinRoom(
    boardId: string,
    joinCode: string,
    displayName?: string,
    useRemoteTitle?: boolean
  ): Promise<void> {
    await getTauriInvoke()<void>("join_p2p_room", {
      boardId,
      joinCode,
      displayName: displayName?.trim() || null,
      useRemoteTitle: Boolean(useRemoteTitle),
    });
  }

  async syncRoomTabs(boardId: string, tabs: RoomTabMeta[]): Promise<void> {
    await getTauriInvoke()<void>("sync_p2p_tabs", { boardId, tabs });
  }

  async closeRoom(boardId: string): Promise<RoomShareState> {
    return getTauriInvoke()<RoomShareState>("close_p2p_room", { boardId });
  }

  async syncLocaleMenu(locale: "vi" | "en"): Promise<void> {
    return getTauriInvoke()<void>("sync_locale_menu", { locale });
  }

  async addAsset(boardId: string, bytes: Uint8Array, extension: string): Promise<string> {
    return getTauriInvoke()<string>("add_board_asset", {
      boardId,
      extension,
      bytes: Array.from(bytes),
    });
  }

  async readAsset(boardId: string, assetRef: string): Promise<Uint8Array | null> {
    const buffer = await getTauriInvoke()<ArrayBuffer>("read_board_asset", { boardId, assetRef });
    if (!buffer || buffer.byteLength === 0) return null;
    return new Uint8Array(buffer);
  }

  async publishCursor(
    boardId: string,
    payload: EphemeralPayload & { sheetId?: string | null }
  ): Promise<void> {
    const cursorPayload = {
      peerId: payload.peerId,
      peerName: payload.peerName,
      x: payload.cursor?.x ?? 0,
      y: payload.cursor?.y ?? 0,
      selectedIds: payload.selectedIds,
      sheetId: payload.sheetId ?? null,
    };
    await getTauriInvoke()<void>("update_p2p_cursor", {
      boardId,
      payload: cursorPayload,
    });
  }

  async getRoomShareState(boardId: string): Promise<RoomShareState> {
    return getTauriInvoke()<RoomShareState>("get_p2p_room_state", { boardId });
  }

  async setRoomActive(boardId: string, active: boolean, displayName?: string): Promise<void> {
    await getTauriInvoke()<void>("set_p2p_room_active", {
      boardId,
      active,
      displayName: displayName?.trim() || null,
    });
  }

  async setPeerRole(
    boardId: string,
    peerId: string,
    role: BoardAccessRole
  ): Promise<RoomShareState> {
    return getTauriInvoke()<RoomShareState>("set_p2p_peer_role", { boardId, peerId, role });
  }

  async kickPeer(boardId: string, peerId: string): Promise<RoomShareState> {
    return getTauriInvoke()<RoomShareState>("kick_p2p_peer", { boardId, peerId });
  }

  async subscribeMergeConflicts(
    boardId: string,
    listener: (conflicts: NodeConflict[]) => void
  ): Promise<Unsubscribe> {
    return listenTauriEvent<NodeConflict[]>(`fsd://board/${boardId}/conflicts`, listener);
  }

  async subscribeMergeConflictsResolved(
    boardId: string,
    listener: (event: MergeConflictsResolvedEvent) => void
  ): Promise<Unsubscribe> {
    return listenTauriEvent<MergeConflictsResolvedEvent>(
      `fsd://board/${boardId}/conflicts-resolved`,
      listener
    );
  }

  async subscribeStorageWarnings(
    listener: (warnings: StorageWarning[]) => void
  ): Promise<Unsubscribe> {
    return listenTauriEvent<StorageWarning[]>("fsd://storage-warnings", listener);
  }

  async subscribeSnapshots(
    boardId: string,
    listener: (items: SnapshotSummary[]) => void
  ): Promise<Unsubscribe> {
    return listenTauriEvent<SnapshotSummary[]>(`fsd://board/${boardId}/snapshots`, listener);
  }

  async getMergeConflicts(boardId: string): Promise<NodeConflict[]> {
    return getTauriInvoke()<NodeConflict[]>("get_merge_conflicts", { boardId });
  }

  async resolveMergeConflicts(
    boardId: string,
    choices: ConflictResolutionEntry[]
  ): Promise<number> {
    return getTauriInvoke()<number>("resolve_merge_conflicts", { boardId, choices });
  }

  async getStorageWarnings(): Promise<StorageWarning[]> {
    return getTauriInvoke()<StorageWarning[]>("get_storage_warnings");
  }

  async dismissStorageWarning(boardId: string, kind: StorageWarningKind): Promise<boolean> {
    return getTauriInvoke()<boolean>("dismiss_storage_warning", { boardId, kind });
  }

  async listSnapshots(boardId: string): Promise<SnapshotSummary[]> {
    return getTauriInvoke()<SnapshotSummary[]>("list_snapshots", { boardId });
  }

  async createSnapshot(
    boardId: string,
    label?: string | null,
    isAuto = false
  ): Promise<SnapshotSummary | null> {
    return getTauriInvoke()<SnapshotSummary | null>("create_snapshot", {
      boardId,
      label: label?.trim() || null,
      isAuto,
    });
  }

  async restoreSnapshot(boardId: string, snapshotId: string): Promise<BoardSnapshot> {
    return getTauriInvoke()<BoardSnapshot>("restore_snapshot", { boardId, snapshotId });
  }

  async deleteSnapshot(boardId: string, snapshotId: string): Promise<void> {
    await getTauriInvoke()<void>("delete_snapshot", { boardId, snapshotId });
  }

  async getUndoRedoState(boardId: string): Promise<UndoRedoState> {
    return getTauriInvoke()<UndoRedoState>("get_undo_redo_state", { boardId });
  }

  async undoBoard(boardId: string): Promise<UndoRedoResult> {
    return getTauriInvoke()<UndoRedoResult>("undo_board", { boardId });
  }

  async redoBoard(boardId: string): Promise<UndoRedoResult> {
    return getTauriInvoke()<UndoRedoResult>("redo_board", { boardId });
  }

  async getMcpServerInfo(): Promise<McpServerInfo> {
    return getTauriInvoke()<McpServerInfo>("get_mcp_server_info");
  }
}
