<script setup lang="ts">
import { ref } from "vue";
import { Toaster } from "vue-sonner";
import type { BoardMeta } from "@drawteam/contract";
import HomeView from "./views/HomeView.vue";
import EditorView from "./views/EditorView.vue";
import { PersistedMockAdapter } from "./lib/canvas/persistedMockAdapter";
import { TauriAdapter } from "./adapters/tauriAdapter";
import type { BackendAdapter } from "./adapters/backendAdapter";

const hasTauriRuntime = Boolean(
  (globalThis as { __TAURI_INTERNALS__?: { invoke?: unknown } }).__TAURI_INTERNALS__?.invoke
);
const adapter: BackendAdapter = hasTauriRuntime ? new TauriAdapter() : new PersistedMockAdapter();

const activeBoard = ref<BoardMeta | null>(null);
</script>

<template>
  <HomeView v-if="!activeBoard" :adapter="adapter" @open-board="activeBoard = $event" />
  <EditorView
    v-else
    :adapter="adapter"
    :board="activeBoard"
    @go-home="activeBoard = null"
    @open-board="activeBoard = $event"
    @board-updated="activeBoard = $event"
  />
  <Toaster position="bottom-right" rich-colors />
</template>
