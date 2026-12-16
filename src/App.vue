<script setup lang="ts">
import { onMounted, ref } from "vue";
import { SHAPE_KINDS, type BoardMeta } from "@drawteam/contract";
import { MockAdapter } from "./adapters/mockAdapter";
import { TauriAdapter } from "./adapters/tauriAdapter";
import type { BackendAdapter } from "./adapters/backendAdapter";

const hasTauriRuntime = Boolean(
  (globalThis as { __TAURI_INTERNALS__?: { invoke?: unknown } }).__TAURI_INTERNALS__?.invoke
);
const adapter: BackendAdapter = hasTauriRuntime ? new TauriAdapter() : new MockAdapter();

const boards = ref<BoardMeta[]>([]);
const errorMessage = ref<string | null>(null);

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
    <section class="fsd-meta">
      <p>Khối v1 hỗ trợ: {{ SHAPE_KINDS.join(", ") }}</p>
      <p>Số board hiện có: {{ boards.length }}</p>
    </section>
  </main>
</template>

<style scoped>
.fsd-shell {
  font-family:
    system-ui,
    -apple-system,
    sans-serif;
  padding: 24px;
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
