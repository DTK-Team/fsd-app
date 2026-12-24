<script setup lang="ts">
import { onBeforeUnmount, onMounted, ref } from "vue";
import { Toaster, toast } from "vue-sonner";
import { CURRENT_SCHEMA_VERSION, type BoardMeta } from "@drawteam/contract";
import HomeView from "./views/HomeView.vue";
import EditorView from "./views/EditorView.vue";
import { PersistedMockAdapter } from "./lib/canvas/persistedMockAdapter";
import { TauriAdapter } from "./adapters/tauriAdapter";
import type { BackendAdapter, Unsubscribe } from "./adapters/backendAdapter";
import { formatFsdErrorMessage, notifyMissingAssets } from "./lib/fsdArchiveUi";

const hasTauriRuntime = Boolean(
  (globalThis as { __TAURI_INTERNALS__?: { invoke?: unknown } }).__TAURI_INTERNALS__?.invoke
);
const adapter: BackendAdapter = hasTauriRuntime ? new TauriAdapter() : new PersistedMockAdapter();

const activeBoard = ref<BoardMeta | null>(null);
const editorRef = ref<InstanceType<typeof EditorView> | null>(null);
const archiveInputRef = ref<HTMLInputElement | null>(null);
let unsubscribeMenu: Unsubscribe | null = null;

function createUntitledBoard(): void {
  const id = String(Date.now());
  const now = new Date().toISOString();
  activeBoard.value = {
    id,
    title: "Untitled",
    schemaVersion: CURRENT_SCHEMA_VERSION,
    appVersion: "0.1.0",
    createdAt: now,
    updatedAt: now,
  };
}

async function handleArchiveFileChange(event: Event): Promise<void> {
  const input = event.target as HTMLInputElement | null;
  const file = input?.files?.[0];
  if (input) input.value = "";
  if (!file) return;

  const filePath = (file as File & { path?: string }).path || file.name;
  try {
    if (!adapter.openFsdArchive) {
      toast.error("Adapter hiện tại chưa hỗ trợ mở tệp .fsd.");
      return;
    }
    const result = await adapter.openFsdArchive(filePath);
    const roleState = result.role === "can_view" ? "Can view" : "Can edit";
    notifyMissingAssets(result.missingAssets, (msg) => toast.warning(msg));
    toast.success(`Đã mở ${file.name} (${roleState})`);
    activeBoard.value = result.snapshot.meta;
  } catch (err: unknown) {
    toast.error(formatFsdErrorMessage(err, "Không thể mở tệp .fsd."));
  }
}

onMounted(async () => {
  if (!adapter.subscribeFileMenu) return;
  unsubscribeMenu = await adapter
    .subscribeFileMenu((action) => {
      if (action === "new") createUntitledBoard();
      else if (action === "open") archiveInputRef.value?.click();
      else if (action === "save") void editorRef.value?.save();
      else if (action === "close") activeBoard.value = null;
    })
    .catch(() => null);
});

onBeforeUnmount(() => {
  unsubscribeMenu?.();
  unsubscribeMenu = null;
});
</script>

<template>
  <input
    ref="archiveInputRef"
    type="file"
    accept=".fsd"
    class="hidden"
    aria-label="Chọn tệp .fsd"
    @change="handleArchiveFileChange"
  />
  <HomeView v-if="!activeBoard" :adapter="adapter" @open-board="activeBoard = $event" />
  <EditorView
    v-else
    ref="editorRef"
    :adapter="adapter"
    :board="activeBoard"
    @go-home="activeBoard = null"
  />
  <Toaster position="bottom-right" rich-colors />
</template>
