import { markRaw, ref, shallowRef } from "vue";
import { check, type DownloadEvent, type Update } from "@tauri-apps/plugin-updater";
import { notify } from "../lib/notify";

const UPDATE_TOAST_ID = "updater:status";

function hasTauriRuntime(): boolean {
  return Boolean(
    (globalThis as { __TAURI_INTERNALS__?: { invoke?: unknown } }).__TAURI_INTERNALS__?.invoke
  );
}

function formatBytes(bytes: number): string {
  if (bytes >= 1024 * 1024) return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
  return `${Math.round(bytes / 1024)} KB`;
}

export interface UseUpdaterOptions {
  checkFn?: () => Promise<Update | null>;
  isTauriRuntime?: () => boolean;
}

export function useUpdater(options: UseUpdaterOptions = {}) {
  const runCheck = options.checkFn ?? check;
  const isTauri = options.isTauriRuntime ?? hasTauriRuntime;
  const checking = ref(false);
  const installing = ref(false);
  const downloadedBytes = ref(0);
  const contentLength = ref<number | null>(null);
  const availableVersion = ref<string | null>(null);
  const lastError = ref<string | null>(null);
  // Tauri `Update` kế thừa `Resource` dùng JS private field (`#rid`): cấm bọc Vue Proxy.
  const pendingUpdate = shallowRef<Update | null>(null);

  async function checkForUpdate(): Promise<Update | null> {
    if (!isTauri() || checking.value) return null;
    checking.value = true;
    lastError.value = null;
    try {
      const update = await runCheck();
      pendingUpdate.value = update ? markRaw(update) : null;
      availableVersion.value = update?.version ?? null;
      return update;
    } catch (err) {
      lastError.value = err instanceof Error ? err.message : String(err);
      return null;
    } finally {
      checking.value = false;
    }
  }

  async function installUpdate(): Promise<boolean> {
    const update = pendingUpdate.value;
    if (!isTauri() || !update || installing.value) return false;
    installing.value = true;
    downloadedBytes.value = 0;
    contentLength.value = null;
    lastError.value = null;
    notify.loading(`Đang tải bản cập nhật v${update.version}...`, {
      id: UPDATE_TOAST_ID,
      closeButton: false,
    });
    try {
      await update.downloadAndInstall((event: DownloadEvent) => {
        if (event.event === "Started") {
          contentLength.value = event.data.contentLength ?? null;
        } else if (event.event === "Progress") {
          downloadedBytes.value += event.data.chunkLength;
          if (contentLength.value) {
            const received = formatBytes(downloadedBytes.value);
            const total = formatBytes(contentLength.value);
            notify.loading(`Đang tải v${update.version}... (${received}/${total})`, {
              id: UPDATE_TOAST_ID,
              closeButton: false,
            });
          }
        }
      });
      pendingUpdate.value = null;
      notify.success("Đã tải và cài đặt bản cập nhật. Hãy khởi động lại ứng dụng.", {
        id: UPDATE_TOAST_ID,
        closeButton: true,
      });
      return true;
    } catch (err) {
      const message = err instanceof Error ? err.message : String(err);
      lastError.value = message;
      notify.error("Cập nhật thất bại", {
        id: UPDATE_TOAST_ID,
        description: message,
        closeButton: true,
      });
      return false;
    } finally {
      installing.value = false;
    }
  }

  return {
    checking,
    installing,
    downloadedBytes,
    contentLength,
    availableVersion,
    lastError,
    pendingUpdate,
    checkForUpdate,
    installUpdate,
  };
}
