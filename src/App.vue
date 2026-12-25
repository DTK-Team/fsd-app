<script setup lang="ts">
import { Toaster } from "vue-sonner";
import HomeView from "./views/HomeView.vue";
import EditorView from "./views/EditorView.vue";
import { PersistedMockAdapter } from "./lib/canvas/persistedMockAdapter";
import { TauriAdapter } from "./adapters/tauriAdapter";
import type { BackendAdapter } from "./adapters/backendAdapter";
import { useActiveBoard } from "./composables/useActiveBoard";

const hasTauriRuntime = Boolean(
  (globalThis as { __TAURI_INTERNALS__?: { invoke?: unknown } }).__TAURI_INTERNALS__?.invoke
);
const adapter: BackendAdapter = hasTauriRuntime ? new TauriAdapter() : new PersistedMockAdapter();

const activeBoard = useActiveBoard(adapter);
</script>

<template>
  <HomeView v-if="!activeBoard" :adapter="adapter" @open-board="activeBoard = $event" />
  <EditorView v-else :adapter="adapter" :board="activeBoard" @go-home="activeBoard = null" />
  <Toaster position="bottom-right" rich-colors />
</template>
