<script setup lang="ts">
import { onMounted, ref } from "vue";
import { FileText, Folder, FolderOpen, FolderPlus, Plus, RefreshCw, Users } from "lucide-vue-next";
import { toast } from "vue-sonner";
import type { BoardMeta } from "@drawteam/contract";
import type { BackendAdapter } from "../adapters/backendAdapter";
import { useBoards } from "../composables/useBoards";
import CreateBoardDialog from "../components/dialogs/CreateBoardDialog.vue";
import { formatDateTime } from "../lib/format";

const props = defineProps<{ adapter: BackendAdapter }>();
const emit = defineEmits<{ (e: "open-board", board: BoardMeta): void }>();

const {
  soloBoards,
  teamSpaces,
  loading,
  error,
  loadBoards,
  createSoloBoard,
  createTeamSpace,
  joinTeamSpace,
} = useBoards(props.adapter);

const showCreateModal = ref(false);
const createError = ref<string | null>(null);
const creating = ref(false);

const teamModalMode = ref<"create" | "join" | null>(null);
const teamInput = ref("");
const teamError = ref<string | null>(null);

onMounted(() => {
  void loadBoards();
});

function openCreateModal() {
  createError.value = null;
  showCreateModal.value = true;
}

async function handleCreateBoard(title: string) {
  creating.value = true;
  createError.value = null;
  try {
    const board = await createSoloBoard(title);
    showCreateModal.value = false;
    toast.success("Đã tạo trang mới.");
    emit("open-board", board);
  } catch (createErr: unknown) {
    createError.value = createErr instanceof Error ? createErr.message : "Không thể tạo trang mới.";
  } finally {
    creating.value = false;
  }
}

function handleOpenFile() {
  // TODO(DRA-10): kết nối hộp thoại mở file .fsd ZIP thật.
  toast.info("Tính năng mở tệp .fsd từ ổ đĩa đang được tích hợp (DRA-10).");
}

function openTeamModal(mode: "create" | "join") {
  teamInput.value = "";
  teamError.value = null;
  teamModalMode.value = mode;
}

function handleTeamSubmit() {
  const value = teamInput.value.trim();
  if (!value) {
    teamError.value =
      teamModalMode.value === "create"
        ? "Tên Team Space không được để trống."
        : "Vui lòng nhập mã joinCode.";
    return;
  }
  if (teamModalMode.value === "create") {
    const folder = createTeamSpace(value);
    toast.success(`Đã tạo Team Space "${folder.name}" (Mã: ${folder.joinCode}).`);
  } else {
    const folder = joinTeamSpace(value);
    toast.success(`Đã tham gia Team Space (${folder.joinCode}).`);
  }
  teamInput.value = "";
  teamError.value = null;
  teamModalMode.value = null;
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

      <!-- Khu vực 2: TeamSpace -->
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
              @click="openTeamModal('join')"
            >
              <Users class="h-4 w-4 text-[var(--text-secondary)]" />
              Tham gia Team Space
            </button>
            <button
              type="button"
              class="inline-flex cursor-pointer items-center gap-1.5 rounded-md bg-[var(--primary)] px-3 py-1.5 text-sm font-medium text-[var(--primary-fg)] transition hover:opacity-90"
              @click="openTeamModal('create')"
            >
              <FolderPlus class="h-4 w-4" />
              Tạo Team Space
            </button>
          </div>
        </div>

        <div
          v-if="teamSpaces.length === 0"
          class="rounded-lg border border-dashed border-[var(--border-strong)] bg-[var(--bg-app)] p-6 text-center text-sm text-[var(--text-secondary)]"
        >
          Chưa có Team Space nào. Nhấn <strong>Tạo Team Space</strong> hoặc nhập mã
          <code class="rounded bg-[var(--bg-surface)] px-1.5 py-0.5 text-xs">joinCode</code> để tham
          gia cùng nhóm.
        </div>

        <div v-else class="grid grid-cols-1 gap-4 sm:grid-cols-2">
          <div
            v-for="space in teamSpaces"
            :key="space.id"
            class="flex items-center justify-between rounded-lg border border-[var(--border-default)] bg-[var(--bg-app)] p-4"
          >
            <div class="flex items-center gap-3">
              <div
                class="flex h-9 w-9 items-center justify-center rounded-lg bg-[var(--accent-soft)] text-[var(--accent-primary)]"
              >
                <Folder class="h-4 w-4" />
              </div>
              <div>
                <p class="text-sm font-semibold">{{ space.name }}</p>
                <p class="text-xs text-[var(--text-secondary)]">
                  Mã: <span class="font-mono">{{ space.joinCode }}</span> ·
                  {{ space.boardIds.length }} tệp .fsd
                </p>
              </div>
            </div>
            <span
              class="rounded-full bg-[var(--accent-soft)] px-2.5 py-0.5 text-xs font-medium text-[var(--accent-primary)]"
            >
              {{ space.role === "edit" ? "Can edit" : "Can view" }}
            </span>
          </div>
        </div>
      </section>
    </main>

    <CreateBoardDialog
      :open="showCreateModal"
      :submitting="creating"
      :external-error="createError"
      @close="showCreateModal = false"
      @submit="handleCreateBoard"
    />

    <!-- Dialog Tạo / Tham gia Team Space -->
    <div
      v-if="teamModalMode"
      class="fixed inset-0 z-50 flex items-center justify-center bg-black/40 p-4"
      @click.self="teamModalMode = null"
    >
      <div
        class="w-full max-w-md rounded-xl border border-[var(--border-default)] bg-[var(--bg-app)] p-5 shadow-lg"
      >
        <h3 class="text-base font-semibold">
          {{ teamModalMode === "create" ? "Tạo Team Space" : "Tham gia Team Space" }}
        </h3>
        <input
          v-model="teamInput"
          type="text"
          :placeholder="
            teamModalMode === 'create' ? 'Nhập tên thư mục nhóm...' : 'Nhập mã joinCode...'
          "
          class="mt-3 w-full rounded-md border border-[var(--border-default)] bg-[var(--bg-app)] px-3 py-2 text-sm outline-none focus:border-[var(--accent-primary)]"
          @input="teamError = null"
          @keydown.enter="handleTeamSubmit"
        />
        <p v-if="teamError" role="alert" class="mt-1.5 text-xs text-[var(--danger)]">
          {{ teamError }}
        </p>
        <div class="mt-4 flex justify-end gap-2">
          <button
            type="button"
            class="cursor-pointer rounded-md border border-[var(--border-default)] px-3 py-1.5 text-sm"
            @click="teamModalMode = null"
          >
            Hủy
          </button>
          <button
            type="button"
            class="cursor-pointer rounded-md bg-[var(--primary)] px-3 py-1.5 text-sm font-medium text-[var(--primary-fg)]"
            @click="handleTeamSubmit"
          >
            Xác nhận
          </button>
        </div>
      </div>
    </div>
  </div>
</template>
