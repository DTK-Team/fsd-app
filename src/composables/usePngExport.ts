import { ref } from "vue";
import type { BackendAdapter } from "../adapters/backendAdapter";
import type { ExportPngRequest } from "../components/dialogs/ExportModal.vue";
import type { ExportBackground, ExportRect, ExportScale } from "../lib/export/pngExport";
import { notify } from "../lib/notify";
import { useLocale } from "./useLocale";

const BLOB_REVOKE_DELAY_MS = 1000;

export interface ExportStageApi {
  setExportingCanvas?(active: boolean): Promise<void>;
  exportPngBlob(options: {
    rect: ExportRect;
    scale: ExportScale;
    background: ExportBackground;
    includeGrid: boolean;
    includeNodeIds: ReadonlySet<string> | null;
  }): Promise<Blob>;
}

async function blobToByteArray(blob: Blob): Promise<number[]> {
  return Array.from(new Uint8Array(await blob.arrayBuffer()));
}

function downloadBlobInBrowser(blob: Blob, filename: string): void {
  const url = URL.createObjectURL(blob);
  const anchor = document.createElement("a");
  anchor.href = url;
  anchor.download = filename;
  document.body.appendChild(anchor);
  anchor.click();
  anchor.remove();
  setTimeout(() => URL.revokeObjectURL(url), BLOB_REVOKE_DELAY_MS);
}

export function usePngExport(options: {
  adapter: BackendAdapter;
  getStageApi: () => ExportStageApi | null;
}) {
  const { t } = useLocale();
  const showExportModal = ref(false);
  const exportingPng = ref(false);
  const exportPngError = ref<string | null>(null);

  function openExportModal(): void {
    exportPngError.value = null;
    showExportModal.value = true;
  }

  function closeExportModal(): void {
    if (exportingPng.value) return;
    showExportModal.value = false;
  }

  function clearExportError(): void {
    exportPngError.value = null;
  }

  async function runExportPng(request: ExportPngRequest): Promise<void> {
    if (exportingPng.value || request.targets.length === 0) return;
    const stageApi = options.getStageApi();
    if (!stageApi) {
      exportPngError.value = t("export.failed");
      return;
    }

    exportingPng.value = true;
    exportPngError.value = null;
    try {
      const rendered: Array<{ filename: string; blob: Blob }> = [];
      await stageApi.setExportingCanvas?.(true);
      try {
        for (const target of request.targets) {
          const blob = await stageApi.exportPngBlob({
            rect: target.rect,
            scale: request.scale,
            background: request.background,
            includeGrid: request.includeGrid,
            includeNodeIds: target.includeNodeIds,
          });
          rendered.push({ filename: target.filename, blob });
        }
      } finally {
        await stageApi.setExportingCanvas?.(false);
      }

      if (rendered.length === 1) {
        const item = rendered[0];
        if (options.adapter.pickSavePngPath && options.adapter.savePngFile) {
          const destPath = await options.adapter.pickSavePngPath(
            item.filename,
            t("export.dialogSaveTitle")
          );
          if (!destPath) return;
          await options.adapter.savePngFile(destPath, await blobToByteArray(item.blob));
        } else {
          downloadBlobInBrowser(item.blob, item.filename);
        }
        showExportModal.value = false;
        notify.success(t("export.successSingle"), { id: "export-png" });
        return;
      }

      if (options.adapter.pickExportFolder && options.adapter.savePngBatch) {
        const folderPath = await options.adapter.pickExportFolder(t("export.dialogFolderTitle"));
        if (!folderPath) return;
        const files = await Promise.all(
          rendered.map(async (item) => ({
            filename: item.filename,
            bytes: await blobToByteArray(item.blob),
          }))
        );
        await options.adapter.savePngBatch(folderPath, files);
      } else {
        for (const item of rendered) {
          downloadBlobInBrowser(item.blob, item.filename);
        }
      }

      showExportModal.value = false;
      notify.success(t("export.successMulti").replace("{n}", String(rendered.length)), {
        id: "export-png",
      });
    } catch (err: unknown) {
      const msg = typeof err === "string" ? err : err instanceof Error ? err.message : "";
      const isInternalCode =
        msg === "PNG_STAGE_NOT_READY" ||
        msg === "PNG_CONTEXT_FAILED" ||
        msg === "PNG_ENCODE_FAILED";
      exportPngError.value = isInternalCode || !msg.trim() ? t("export.failed") : msg.trim();
    } finally {
      exportingPng.value = false;
    }
  }

  return {
    showExportModal,
    exportingPng,
    exportPngError,
    openExportModal,
    closeExportModal,
    clearExportError,
    runExportPng,
  };
}
