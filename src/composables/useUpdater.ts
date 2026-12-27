import { ref } from "vue";
import { check, type DownloadEvent, type Update } from "@tauri-apps/plugin-updater";
import { notify } from "../lib/notify";

const UPDATE_TOAST_ID = "updater:status";

const HAS_TAURI_RUNTIME = Boolean(
  (globalThis as { __TAURI_INTERNALS__?: { invoke?: unknown } }).__TAURI_INTERNALS__?.invoke
);

function formatBytes(bytes: number): string {
  if (bytes >= 1024 * 1024) return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
  return `${Math.round(bytes / 1024)} KB`;
}

export function useUpdater() {
  const checking = ref(false);
  const installing = ref(false);
  const downloadedBytes = ref(0);
  const contentLength = ref<number | null>(null);
  const availableVersion = ref<string | null>(null);
  const lastError = ref<string | null>(null);
  const pendingUpdate = ref<Update | null>(null);

  async function checkForUpdate(): Promise<Update | null> {
    if (!HAS_TAURI_RUNTIME || checking.value) return null;
    checking.value = true;
    lastError.value = null;
    try {
      const update = await check();
      pendingUpdate.value = update;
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
    if (!HAS_TAURI_RUNTIME || !update || installing.value) return false;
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
