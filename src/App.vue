<script setup lang="ts">
import { onMounted, ref } from "vue";
import CanvasStage from "./components/canvas/CanvasStage.vue";
import { DRAG_DATA_TYPE } from "./lib/canvas/tokens";
import { createSampleSnapshot } from "./lib/canvas/sample";
import { SHAPE_KINDS, type BoardMeta, type ShapeKind } from "@drawteam/contract";
import { MockAdapter } from "./adapters/mockAdapter";
import { TauriAdapter } from "./adapters/tauriAdapter";
import type { BackendAdapter } from "./adapters/backendAdapter";

const hasTauriRuntime = Boolean(
  (globalThis as { __TAURI_INTERNALS__?: { invoke?: unknown } }).__TAURI_INTERNALS__?.invoke
);
const adapter: BackendAdapter = hasTauriRuntime
  ? new TauriAdapter()
  : new MockAdapter(import.meta.env.DEV ? createSampleSnapshot(20) : undefined);

const boards = ref<BoardMeta[]>([]);
const errorMessage = ref<string | null>(null);
// TODO(DRA-4): board id gõ cứng + nút dev tạm; Thư Lâm (DRA-6) thay bằng App Shell/palette.
const BOARD_ID = "board-starter";
const isDev = import.meta.env.DEV;
const canEdit = ref(true);
const canvas = ref<InstanceType<typeof CanvasStage> | null>(null);
function onPaletteDragStart(e: DragEvent, kind: ShapeKind) {
  e.dataTransfer?.setData(DRAG_DATA_TYPE, kind);
}

onMounted(async () => {
  try {
    boards.value = await adapter.listBoards();
  } catch (err: unknown) {
    errorMessage.value = err instanceof Error ? err.message : "Không thể tải danh sách board.";
  }
});
</script>

<template>
  <main class="fsd-shell">
    <header class="fsd-header">
      <h1>DrawTeam (FSD)</h1>
      <span class="fsd-badge">Adapter: {{ adapter.mode }}</span>
    </header>
    <p v-if="errorMessage" role="alert" class="fsd-error">{{ errorMessage }}</p>
    <section v-if="isDev" class="fsd-meta">
      <span>Số board: {{ boards.length }}</span>
      <label><input v-model="canEdit" type="checkbox" /> canEdit</label>
      <button
        v-for="kind in SHAPE_KINDS"
        :key="kind"
        draggable="true"
        @click="canvas?.createShapeAt(kind)"
        @dragstart="onPaletteDragStart($event, kind)"
      >
        {{ kind }}
      </button>
      <button @click="canvas?.zoomOut()">−</button>
      <button @click="canvas?.zoomIn()">+</button>
      <button @click="canvas?.resetView()">Reset</button>
    </section>
    <div class="fsd-canvas">
      <CanvasStage ref="canvas" :adapter="adapter" :board-id="BOARD_ID" :can-edit="canEdit" />
    </div>
  </main>
</template>

<style scoped>
.fsd-shell {
  display: flex;
  flex-direction: column;
  height: 100vh;
  box-sizing: border-box;
  font-family:
    system-ui,
    -apple-system,
    sans-serif;
  padding: 24px;
}
.fsd-meta {
  display: flex;
  align-items: center;
  gap: 8px;
  margin: 8px 0;
}
.fsd-canvas {
  flex: 1;
  min-height: 0;
  border: 1px solid #e4e4e7;
}
.fsd-header {
  display: flex;
  align-items: center;
  gap: 12px;
}
.fsd-error {
  color: #b91c1c;
}
</style>
