<script setup lang="ts">
import { onMounted, ref } from "vue";
import { FileText, FolderOpen, FolderPlus, Plus, RefreshCw, Users } from "lucide-vue-next";
import { toast } from "vue-sonner";
import type { BoardMeta } from "@drawteam/contract";
import type { BackendAdapter } from "../adapters/backendAdapter";
import { useBoards } from "../composables/useBoards";
import CreateBoardDialog from "../components/dialogs/CreateBoardDialog.vue";
import { formatDateTime } from "../lib/format";

const props = defineProps<{ adapter: BackendAdapter }>();
const emit = defineEmits<{ (e: "open-board", board: BoardMeta): void }>();

const { soloBoards, loading, error, loadBoards } = useBoards(props.adapter);

const showCreateModal = ref(false);

onMounted(() => {
  void loadBoards();
});

function openCreateModal() {
  showCreateModal.value = true;
}

function handleCreateBoard() {
  // TODO(DRA-10): gọi Tauri IPC tạo tệp .fsd thật khi DRA-10 hoàn tất.
  showCreateModal.value = false;
  toast.info("Tính năng tạo tệp .fsd mới đang được tích hợp (DRA-10).");
}

function handleOpenFile() {
  // TODO(DRA-10): kết nối hộp thoại mở file .fsd ZIP thật.
  toast.info("Tính năng mở tệp .fsd từ ổ đĩa đang được tích hợp (DRA-10).");
}
</script>

<template>
  <div class="min-h-screen bg-[var(--bg-canvas)] text-[var(--text-primary)]">
    <header
      class="flex h-14 items-center justify-between border-b border-[var(--border-default)] bg-[var(--bg-app)] px-6"
    >
      <div class="flex items-center gap-2.5">
        <img src="/brand/logo-transparent.png" alt="DrawTeam" class="h-7 w-7" />
        <span class="text-base font-semibold tracking-tight">DrawTeam (FSD)</span>
      </div>
      <div class="flex items-center gap-2">
        <button
          type="button"
          class="inline-flex cursor-pointer items-center gap-1.5 rounded-md border border-[var(--border-default)] bg-[var(--bg-app)] px-3 py-1.5 text-sm font-medium text-[var(--text-primary)] transition hover:bg-[var(--bg-surface)]"
          @click="handleOpenFile"
        >
          <FolderOpen class="h-4 w-4 text-[var(--text-secondary)]" />
          Mở file .fsd
        </button>
        <button
          type="button"
          class="inline-flex cursor-pointer items-center gap-1.5 rounded-md bg-[var(--primary)] px-3 py-1.5 text-sm font-medium text-[var(--primary-fg)] transition hover:opacity-90"
          @click="openCreateModal"
        >
          <Plus class="h-4 w-4" />
          Tạo trang mới
        </button>
      </div>
    </header>

    <main class="mx-auto max-w-5xl space-y-8 p-6">
      <!-- Khu vực 1: Solo (Local) -->
      <section class="space-y-3" aria-labelledby="solo-heading">
        <div class="flex items-center justify-between">
          <div>
            <h2 id="solo-heading" class="text-base font-semibold">Solo (Local)</h2>
            <p class="text-xs text-[var(--text-secondary)]">
              Các Board (.fsd) lưu cục bộ trên máy của bạn
            </p>
          </div>
          <span class="text-xs text-[var(--text-secondary)]"> {{ soloBoards.length }} Board </span>
        </div>

        <!-- Loading -->
        <div v-if="loading" class="grid grid-cols-1 gap-4 sm:grid-cols-3">
          <div
            v-for="i in 3"
            :key="i"
            class="h-28 animate-pulse rounded-lg border border-[var(--border-default)] bg-[var(--bg-app)]"
          />
        </div>

        <!-- Error -->
        <div
          v-else-if="error"
          role="alert"
          class="flex items-center justify-between rounded-lg border border-[var(--danger)] bg-[var(--danger-soft)] p-4 text-sm text-[var(--danger)]"
        >
          <span>{{ error }}</span>
          <button
            type="button"
            class="inline-flex cursor-pointer items-center gap-1 rounded border border-[var(--danger)] px-2.5 py-1 text-xs font-medium"
            @click="loadBoards"
          >
            <RefreshCw class="h-3.5 w-3.5" />
            Thử lại
          </button>
        </div>

        <!-- Empty -->
        <div
          v-else-if="soloBoards.length === 0"
          class="flex flex-col items-center justify-center rounded-lg border border-dashed border-[var(--border-strong)] bg-[var(--bg-app)] py-10 text-center"
        >
          <FileText class="mb-2 h-8 w-8 text-[var(--text-secondary)]" />
          <p class="text-sm font-medium">Chưa có trang wireframe nào</p>
          <p class="mb-4 text-xs text-[var(--text-secondary)]">
            Tạo Board đầu tiên để bắt đầu vẽ wireframe cục bộ.
          </p>
          <button
            type="button"
            class="inline-flex cursor-pointer items-center gap-1.5 rounded-md bg-[var(--primary)] px-3 py-1.5 text-sm font-medium text-[var(--primary-fg)]"
            @click="openCreateModal"
          >
            <Plus class="h-4 w-4" />
            Tạo trang wireframe đầu tiên
          </button>
        </div>

        <!-- Populated -->
        <div v-else class="grid grid-cols-1 gap-4 sm:grid-cols-3">
          <button
            v-for="board in soloBoards"
            :key="board.id"
            type="button"
            class="group flex cursor-pointer flex-col items-start rounded-lg border border-[var(--border-default)] bg-[var(--bg-app)] p-4 text-left transition hover:border-[var(--accent-primary)] hover:shadow-xs"
            @click="emit('open-board', board)"
          >
            <div class="flex w-full items-center justify-between">
              <FileText
                class="h-4 w-4 text-[var(--text-secondary)] group-hover:text-[var(--accent-primary)]"
              />
              <span class="text-[11px] text-[var(--text-secondary)]">
                v{{ board.schemaVersion }}
              </span>
            </div>
            <span class="mt-3 line-clamp-1 text-sm font-semibold">{{ board.title }}</span>
            <span class="mt-1 text-xs text-[var(--text-secondary)]">
              Cập nhật: {{ formatDateTime(board.updatedAt) }}
            </span>
          </button>
        </div>
      </section>

      <hr class="border-[var(--border-default)]" />

      <!-- Khu vực 2: Team Space -->
      <section class="space-y-3" aria-labelledby="teamspace-heading">
        <div class="flex flex-wrap items-center justify-between gap-2">
          <div>
            <h2 id="teamspace-heading" class="text-base font-semibold">Team Space</h2>
            <p class="text-xs text-[var(--text-secondary)]">
              Thư mục chia sẻ nhiều tệp .fsd & đồng bộ P2P cùng nhóm
            </p>
          </div>
          <div class="flex items-center gap-2">
            <button
              type="button"
              class="inline-flex cursor-pointer items-center gap-1.5 rounded-md border border-[var(--border-default)] bg-[var(--bg-app)] px-3 py-1.5 text-sm font-medium transition hover:bg-[var(--bg-surface)]"
            >
              <Users class="h-4 w-4 text-[var(--text-secondary)]" />
              Tham gia Team Space
            </button>
            <button
              type="button"
              class="inline-flex cursor-pointer items-center gap-1.5 rounded-md bg-[var(--primary)] px-3 py-1.5 text-sm font-medium text-[var(--primary-fg)] transition hover:opacity-90"
            >
              <FolderPlus class="h-4 w-4" />
              Tạo Team Space
            </button>
          </div>
        </div>

        <div
          class="rounded-lg border border-dashed border-[var(--border-strong)] bg-[var(--bg-app)] p-6 text-center text-sm text-[var(--text-secondary)]"
        >
          Chưa có Team Space nào. Nhấn <strong>Tạo Team Space</strong> hoặc
          <strong>Tham gia Team Space</strong> để cộng tác cùng nhóm.
        </div>
      </section>
    </main>

    <CreateBoardDialog
      :open="showCreateModal"
      @close="showCreateModal = false"
      @submit="handleCreateBoard"
    />
  </div>
</template>
