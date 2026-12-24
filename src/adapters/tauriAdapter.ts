import type {
  BoardCommand,
  BoardDelta,
  BoardMeta,
  BoardSnapshot,
  EphemeralPayload,
  OpenFsdResult,
} from "@drawteam/contract";
import type {
  BackendAdapter,
  BoardDeltaListener,
  EphemeralListener,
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

  async dispatchCommand(boardId: string, command: BoardCommand): Promise<BoardSnapshot> {
    return getTauriInvoke()<BoardSnapshot>("dispatch_command", { boardId, command });
  }

  async subscribeDelta(boardId: string, listener: BoardDeltaListener): Promise<Unsubscribe> {
    return listenTauriEvent<BoardDelta>(`fsd://board/${boardId}/delta`, listener);
  }

  async subscribeEphemeral(boardId: string, listener: EphemeralListener): Promise<Unsubscribe> {
    return listenTauriEvent<EphemeralPayload>(`fsd://board/${boardId}/ephemeral`, listener);
  }

  async exportFsdArchive(boardId: string, destPath: string): Promise<void> {
    await getTauriInvoke()<void>("export_fsd_archive", { boardId, destPath });
  }

  async openFsdArchive(archivePath: string): Promise<OpenFsdResult> {
    return getTauriInvoke()<OpenFsdResult>("open_fsd_archive", { archivePath });
  }
}
