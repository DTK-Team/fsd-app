<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref } from "vue";
import {
  ChevronDown,
  ClipboardPaste,
  LayoutGrid,
  LayoutTemplate,
  Link2,
  MoreHorizontal,
  Plus,
  RefreshCw,
  Search,
  UserPlus,
  X,
} from "lucide-vue-next";
import { toast } from "vue-sonner";
import type { BoardMeta } from "@drawteam/contract";
import type { BackendAdapter } from "../adapters/backendAdapter";
import {
  useBoards,
  type SpaceKind,
  type WorkspaceBoardItem,
  type WorkspaceFilter,
  type WorkspaceViewMode,
} from "../composables/useBoards";
import { formatDateTime } from "../lib/format";

interface CursorColorOption {
  color: string;
  bg: string;
  label: string;
}

const SAMPLE_ROOM_LINK = "fsd.app/room/wf-8a92k";

const ROLE_OPTIONS: readonly { value: "edit" | "view"; label: string }[] = [
  { value: "edit", label: "Edit" },
  { value: "view", label: "View" },
];

const FILTER_OPTIONS: { value: WorkspaceFilter; label: string }[] = [
  { value: "all", label: "Tất cả" },
  { value: "solo", label: "Solo" },
  { value: "team", label: "Team" },
];

const VIEW_OPTIONS: { value: WorkspaceViewMode; label: string }[] = [
  { value: "list", label: "List" },
  { value: "grid", label: "Grid" },
];

const WORKSPACE_TITLES: Record<WorkspaceFilter, string> = {
  all: "Tất cả trang",
  solo: "Solo (Local)",
  team: "Team Space",
};

const CURSOR_COLORS: CursorColorOption[] = [
  { color: "#10b981", bg: "#ecfdf5", label: "Xanh lá" },
  { color: "#7c3aed", bg: "#f5f3ff", label: "Tím" },
  { color: "#f59e0b", bg: "#fffbeb", label: "Cam" },
  { color: "#ec4899", bg: "#fdf2f8", label: "Hồng" },
];

const props = defineProps<{ adapter: BackendAdapter }>();
const emit = defineEmits<{ (e: "open-board", board: BoardMeta): void }>();

const {
  items,
  filteredItems,
  groupedTeamItems,
  livePeersCount,
  roomMembers,
  loading,
  error,
  activeFilter,
  activeView,
  searchQuery,
  loadBoards,
  createBoardItem,
  joinRoomItem,
  updateMemberRole,
  kickMember,
} = useBoards(props.adapter);

const searchInputRef = ref<HTMLInputElement | null>(null);
const joinCodeInputRef = ref<HTMLInputElement | null>(null);
const collapsedSpaces = ref<Record<string, boolean>>({});
const creatingBoard = ref(false);

// Modal 2: Tham gia phòng P2P
const modalJoinOpen = ref(false);
const joinCode = ref("");
const joinDisplayName = ref("Lâm Thư");
const joinError = ref<string | null>(null);
const selectedCursorColor = ref<string>(CURSOR_COLORS[0].color);
const pastedFeedback = ref(false);
let pasteTimer: ReturnType<typeof setTimeout> | null = null;

// Modal 3: Quản lý quyền truy cập
const modalAccessOpen = ref(false);
const activeAccessSpace = ref("Core");

const workspaceTitle = computed(() => WORKSPACE_TITLES[activeFilter.value]);

const workspaceMeta = computed(() => {
  const peerLabel =
    livePeersCount.value > 0 ? `${livePeersCount.value} peer đang hoạt động` : "Chỉ lưu trên máy";
  return `${filteredItems.value.length} tệp · ${peerLabel}`;
});

const filterCounts = computed<Record<WorkspaceFilter, number>>(() => ({
  all: items.value.length,
  solo: items.value.filter((i) => i.space === "solo").length,
  team: items.value.filter((i) => i.space === "team").length,
}));

const teamGroups = computed(() => Object.entries(groupedTeamItems.value));


const accessRoomLink = computed(
  () => `fsd.app/room/${activeAccessSpace.value.toLowerCase()}-8a92k`
);

function displayName(name: string): string {
  return name.replace(/\.fsd$/i, "");
}

function getFilterTooltip(filter: WorkspaceFilter): string {
  return `${WORKSPACE_TITLES[filter]} (${filterCounts.value[filter]})`;
}

function getGroupPeersCount(rows: WorkspaceBoardItem[]): number {
  return rows.reduce((sum, row) => sum + row.peersOnline, 0);
}

function toggleSpaceCollapse(groupName: string): void {
  collapsedSpaces.value[groupName] = !collapsedSpaces.value[groupName];
}

function handleOpenBoard(item: WorkspaceBoardItem): void {
  emit("open-board", item.meta);
}

function buildUntitledName(): string {
  const existing = new Set(items.value.map((item) => item.name.toLowerCase()));
  const base = "untitled.fsd";
  if (!existing.has(base)) return "Untitled.fsd";
  let index = 2;
  while (existing.has(`untitled-${index}.fsd`)) {
    index += 1;
  }
  return `Untitled-${index}.fsd`;
}

async function handleQuickCreate(space: SpaceKind, spaceLabel?: string): Promise<void> {
  if (creatingBoard.value) return;
  creatingBoard.value = true;
  try {
    const defaultName = buildUntitledName();
    const created = createBoardItem(defaultName, space, spaceLabel);
    if (!created.ok) {
      toast.error(created.message);
      return;
    }

    const boardMeta: BoardMeta = created.item.meta;

    toast.success(
      space === "team"
        ? `Đã tạo ${created.item.name} trong ${created.item.spaceLabel}`
        : `Đã tạo ${created.item.name}`
    );
    emit("open-board", boardMeta);
  } finally {
    creatingBoard.value = false;
  }
}

// --- Modal 2 handlers ---
function openJoinModal(): void {
  joinError.value = null;
  modalJoinOpen.value = true;
}

function closeJoinModal(): void {
  modalJoinOpen.value = false;
  joinError.value = null;
}

function focusJoinCode(): void {
  joinCodeInputRef.value?.focus();
}

async function handlePasteJoinCode(): Promise<void> {
  let clipboardText = "";
  let usedFallback = false;
  try {
    if (navigator.clipboard?.readText) {
      clipboardText = (await navigator.clipboard.readText()).trim();
    } else {
      usedFallback = true;
    }
  } catch (err: unknown) {
    usedFallback = true;
    if (err instanceof Error && err.name === "NotAllowedError") {
      // Quyền clipboard bị từ chối: điền mã phòng mẫu để người dùng thao tác nhanh.
    }
  }

  joinCode.value = clipboardText || SAMPLE_ROOM_LINK;
  joinError.value = null;
  focusJoinCode();
  pastedFeedback.value = true;
  if (pasteTimer) clearTimeout(pasteTimer);
  pasteTimer = setTimeout(() => {
    pastedFeedback.value = false;
  }, 1500);

  if (clipboardText) {
    toast.success("Đã dán link phòng");
  } else if (usedFallback) {
    toast.info("Không đọc được clipboard — đã điền mã phòng mẫu");
  } else {
    toast.info("Clipboard trống — đã điền mã phòng mẫu");
  }
}

function handleJoinSubmit(): void {
  const trimmedCode = joinCode.value.trim();
  if (!trimmedCode) {
    joinError.value = "Vui lòng nhập link hoặc mã phòng.";
    return;
  }
  const displayNameVal = joinDisplayName.value.trim() || "Lâm Thư";
  const selectedColor =
    CURSOR_COLORS.find((c) => c.color === selectedCursorColor.value) ?? CURSOR_COLORS[0];
  const created = joinRoomItem(trimmedCode, displayNameVal, selectedColor.label);
  if (!created) {
    joinError.value = "Mã phòng không hợp lệ.";
    return;
  }
  joinCode.value = "";
  joinError.value = null;
  modalJoinOpen.value = false;
  toast.success(`Đã tham gia ${created.spaceLabel} (${displayNameVal} · ${selectedColor.label})`);
}

// --- Modal 3 handlers ---
function openAccessModal(spaceName: string): void {
  activeAccessSpace.value = spaceName;
  modalAccessOpen.value = true;
}

function closeAccessModal(): void {
  modalAccessOpen.value = false;
}

async function handleCopyAccessLink(): Promise<void> {
  const link = accessRoomLink.value;
  try {
    if (!navigator.clipboard?.writeText) {
      toast.error("Trình duyệt không hỗ trợ sao chép tự động. Vui lòng sao chép thủ công.");
      return;
    }
    await navigator.clipboard.writeText(link);
    toast.success(`Đã sao chép ${link}`);
  } catch {
    toast.error("Không thể sao chép liên kết. Vui lòng sao chép thủ công.");
  }
}

function handleRoleChange(memberId: string, value: string): void {
  const role = value === "edit" ? "edit" : "view";
  const updated = updateMemberRole(memberId, role);
  if (updated) {
    toast.success(`Đã đổi quyền ${updated.name} → ${role === "edit" ? "Edit" : "View"}`);
  }
}

function handleKickMember(memberId: string): void {
  const removed = kickMember(memberId);
  if (removed) {
    toast.success(`Đã mời ${removed.name} ra khỏi phòng`);
  }
}

function handleCloseRoom(): void {
  modalAccessOpen.value = false;
  toast.info(`Đã đóng phòng P2P của ${activeAccessSpace.value}`);
}

function handleKeydown(event: KeyboardEvent): void {
  if ((event.metaKey || event.ctrlKey) && event.key.toLowerCase() === "k") {
    event.preventDefault();
    searchInputRef.value?.focus();
    return;
  }
  if (event.key === "Escape") {
    if (modalAccessOpen.value) {
      closeAccessModal();
    } else if (modalJoinOpen.value) {
      closeJoinModal();
    }
  }
}

onMounted(() => {
  window.addEventListener("keydown", handleKeydown);
  void loadBoards();
});

onBeforeUnmount(() => {
  window.removeEventListener("keydown", handleKeydown);
  if (pasteTimer) clearTimeout(pasteTimer);
});
</script>

<template>
  <div class="workspace-shell">
    <!-- Topbar -->
    <header class="topbar">
      <div class="topbar-left">
        <div class="brand">
          <img
            src="/brand/logo-light-bg.png"
            alt="DrawTeam (FSD)"
            class="h-7 w-7 shrink-0 rounded-lg border border-[var(--border-default)] object-contain"
          />
          <span class="brand-title">FSD</span>
        </div>
      </div>

      <div class="search-box">
        <Search class="h-3.5 w-3.5 shrink-0 text-[var(--text-secondary)]" aria-hidden="true" />
        <input
          ref="searchInputRef"
          v-model="searchQuery"
          type="text"
          placeholder="Tìm board hoặc .fsd..."
          aria-label="Tìm kiếm board hoặc tệp .fsd"
        />
        <span class="kbd">⌘K</span>
      </div>

      <div class="actions">
        <button
          type="button"
          class="icon-btn"
          data-tooltip="Tham gia"
          aria-label="Tham gia phòng P2P"
          @click="openJoinModal"
        >
          <UserPlus class="h-[15px] w-[15px]" />
        </button>
        <button
          type="button"
          class="icon-btn primary"
          data-tooltip="Trang Solo mới"
          aria-label="Tạo trang Solo mới"
          :disabled="creatingBoard"
          @click="handleQuickCreate('solo')"
        >
          <Plus class="h-[15px] w-[15px]" />
        </button>
      </div>
    </header>

    <!-- Main Workspace -->
    <main class="workspace-main">
      <div class="content">
        <div class="page-head">
          <div>
            <h1 class="page-title">{{ workspaceTitle }}</h1>
            <p class="page-meta">{{ workspaceMeta }}</p>
          </div>

          <div class="toolbar-right">
            <nav class="filter-tabs" aria-label="Bộ lọc không gian">
              <button
                v-for="opt in FILTER_OPTIONS"
                :key="opt.value"
                type="button"
                class="filter-tab"
                :class="{ active: activeFilter === opt.value }"
                :aria-pressed="activeFilter === opt.value"
                :title="getFilterTooltip(opt.value)"
                @click="activeFilter = opt.value"
              >
                {{ opt.label }}
              </button>
            </nav>

            <div class="seg" role="group" aria-label="Chế độ hiển thị">
              <button
                v-for="opt in VIEW_OPTIONS"
                :key="opt.value"
                type="button"
                :class="{ active: activeView === opt.value }"
                :aria-pressed="activeView === opt.value"
                @click="activeView = opt.value"
              >
                {{ opt.label }}
              </button>
            </div>
          </div>
        </div>

        <!-- Loading -->
        <div v-if="loading" class="grid-view" aria-busy="true">
          <div
            v-for="i in 3"
            :key="i"
            class="h-44 animate-pulse rounded-xl border border-[var(--border-default)] bg-[var(--bg-surface)]"
          />
        </div>

        <!-- Error -->
        <div
          v-else-if="error"
          role="alert"
          class="flex items-center justify-between gap-3 rounded-xl border border-[var(--danger)] bg-[var(--danger-soft)] px-4 py-3 text-sm text-[var(--danger)]"
        >
          <span>{{ error }}</span>
          <button
            type="button"
            class="inline-flex cursor-pointer items-center gap-1.5 rounded-md border border-[var(--danger)] px-2.5 py-1 text-xs font-medium"
            @click="loadBoards"
          >
            <RefreshCw class="h-3.5 w-3.5" />
            Thử lại
          </button>
        </div>

        <!-- Empty -->
        <div v-else-if="filteredItems.length === 0" class="empty-state">
          <div class="empty-title">Chưa có tệp .fsd phù hợp</div>
          <div class="empty-desc">
            Nhấn <strong>+ Trang mới</strong> để tạo board hoặc <strong>Tham gia</strong> bằng mã
            phòng P2P.
          </div>
        </div>

        <!-- Team Space grouped view -->
        <div v-else-if="activeFilter === 'team'" class="space-grid">
          <section
            v-for="[groupName, rows] in teamGroups"
            :key="groupName"
            class="space-node"
            :class="{ collapsed: collapsedSpaces[groupName] }"
          >
            <div
              class="space-header"
              role="button"
              tabindex="0"
              :aria-expanded="!collapsedSpaces[groupName]"
              @click="toggleSpaceCollapse(groupName)"
              @keydown.enter.self="toggleSpaceCollapse(groupName)"
              @keydown.space.prevent.self="toggleSpaceCollapse(groupName)"
            >
              <div class="space-header-left">
                <span class="space-chevron" aria-hidden="true">
                  <ChevronDown class="h-3.5 w-3.5" />
                </span>
                <span class="space-box" aria-hidden="true">
                  <LayoutGrid class="h-3 w-3" />
                </span>
                <span class="space-title">{{ groupName }}</span>
                <span class="space-meta-inline">
                  {{ rows.length }} trang · {{ getGroupPeersCount(rows) }} online
                </span>
              </div>
              <div class="space-header-actions">
                <button
                  type="button"
                  class="space-add-btn"
                  :aria-label="`Tạo trang mới trong ${groupName}`"
                  :title="`Tạo trang mới trong ${groupName}`"
                  @click.stop="handleQuickCreate('team', groupName)"
                >
                  <Plus class="h-3.5 w-3.5" />
                </button>
                <button
                  type="button"
                  class="space-gear"
                  :aria-label="`Tùy chọn ${groupName}`"
                  @click.stop="openAccessModal(groupName)"
                >
                  <MoreHorizontal class="h-4 w-4" />
                </button>
              </div>
            </div>

            <!-- Team Grid -->
            <div v-if="activeView === 'grid'" class="space-children space-children--grid">
              <div
                v-for="item in rows"
                :key="item.id"
                class="board-card"
                role="button"
                tabindex="0"
                @click="handleOpenBoard(item)"
                @keydown.enter="handleOpenBoard(item)"
                @keydown.space.prevent="handleOpenBoard(item)"
              >
                <div class="board-preview" aria-hidden="true">
                  <div class="wire-mock">
                    <div class="wire-bar" />
                    <div class="wire-cols">
                      <div class="wire-box" />
                      <div class="wire-box" />
                    </div>
                  </div>
                </div>
                <div class="board-body">
                  <div class="board-top">
                    <span class="file-cell">
                      <span class="file-icon" aria-hidden="true">
                        <LayoutTemplate class="h-3 w-3" />
                      </span>
                      <span class="file-name">{{ displayName(item.name) }}</span>
                    </span>
                    <span class="role-badge" :class="{ edit: item.role === 'Can edit' }">
                      {{ item.role }}
                    </span>
                  </div>
                  <div class="board-foot">
                    <span>{{ item.spaceLabel }}</span>
                    <span class="peer live">
                      <span class="peer-dot" />
                      {{ item.peersOnline }} online
                    </span>
                  </div>
                </div>
              </div>
            </div>

            <!-- Team List -->
            <div v-else class="space-children">
              <div
                v-for="item in rows"
                :key="item.id"
                class="space-doc-row"
                role="button"
                tabindex="0"
                @click="handleOpenBoard(item)"
                @keydown.enter="handleOpenBoard(item)"
                @keydown.space.prevent="handleOpenBoard(item)"
              >
                <span class="file-cell">
                  <span class="file-icon" aria-hidden="true">
                    <LayoutTemplate class="h-3 w-3" />
                  </span>
                  <span class="file-name">{{ displayName(item.name) }}</span>
                </span>
                <span class="space-doc-right">
                  <span class="role-badge" :class="{ edit: item.role === 'Can edit' }">
                    {{ item.role }}
                  </span>
                  <span class="peer live">
                    <span class="peer-dot" />
                    {{ item.peersOnline }} online
                  </span>
                </span>
              </div>
            </div>
          </section>
        </div>

        <!-- All / Solo Table View -->
        <div v-else-if="activeView === 'list'" class="table-wrap">
          <table>
            <thead>
              <tr>
                <th>Tên</th>
                <th>Space</th>
                <th>Quyền</th>
                <th>Peer online</th>
                <th>Cập nhật</th>
              </tr>
            </thead>
            <tbody>
              <tr
                v-for="item in filteredItems"
                :key="item.id"
                tabindex="0"
                @click="handleOpenBoard(item)"
                @keydown.enter="handleOpenBoard(item)"
                @keydown.space.prevent="handleOpenBoard(item)"
              >
                <td>
                  <div class="file-cell">
                    <span class="file-icon" aria-hidden="true">
                      <LayoutTemplate class="h-3 w-3" />
                    </span>
                    <span class="file-name">{{ displayName(item.name) }}</span>
                  </div>
                </td>
                <td>
                  <span class="space-tag">{{ item.spaceLabel }}</span>
                </td>
                <td>
                  <span class="role-badge" :class="{ edit: item.role === 'Can edit' }">
                    {{ item.role }}
                  </span>
                </td>
                <td>
                  <span v-if="item.space === 'solo'" class="peer">
                    <span class="peer-dot" />
                    Local
                  </span>
                  <span v-else class="peer live">
                    <span class="peer-dot" />
                    {{ item.peersOnline }} online
                  </span>
                </td>
                <td class="updated-cell">{{ formatDateTime(item.updatedAt) }}</td>
              </tr>
            </tbody>
          </table>
        </div>

        <!-- All / Solo Grid View -->
        <div v-else class="grid-view">
          <div
            v-for="item in filteredItems"
            :key="item.id"
            class="board-card"
            role="button"
            tabindex="0"
            @click="handleOpenBoard(item)"
            @keydown.enter="handleOpenBoard(item)"
            @keydown.space.prevent="handleOpenBoard(item)"
          >
            <div class="board-preview" aria-hidden="true">
              <div class="wire-mock">
                <div class="wire-bar" />
                <div class="wire-cols">
                  <div class="wire-box" />
                  <div class="wire-box" />
                </div>
              </div>
            </div>
            <div class="board-body">
              <div class="board-top">
                <span class="file-name">{{ displayName(item.name) }}</span>
                <span class="role-badge" :class="{ edit: item.role === 'Can edit' }">
                  {{ item.role }}
                </span>
              </div>
              <div class="board-foot">
                <span>{{ item.spaceLabel }}</span>
                <span v-if="item.space === 'solo'" class="peer">
                  <span class="peer-dot" />
                  Local
                </span>
                <span v-else class="peer live">
                  <span class="peer-dot" />
                  {{ item.peersOnline }} online
                </span>
              </div>
            </div>
          </div>
        </div>
      </div>
    </main>

    <!-- Modal 2: Tham gia phòng P2P -->
    <div v-if="modalJoinOpen" class="modal-backdrop" @click.self="closeJoinModal">
      <div
        class="modal-card join-dialog"
        role="dialog"
        aria-modal="true"
        aria-labelledby="modal-join-title"
      >
        <form @submit.prevent="handleJoinSubmit">
          <div class="join-head">
            <span id="modal-join-title" class="join-title">Tham gia phòng P2P</span>
            <button type="button" class="access-close" aria-label="Đóng" @click="closeJoinModal">
              <X class="h-4 w-4" />
            </button>
          </div>

          <div class="join-body">
            <div class="join-field">
              <label class="join-label" for="join-code-input">
                Link hoặc mã phòng
                <span class="join-required" aria-hidden="true">*</span>
              </label>
              <div class="join-code-wrap" @click="focusJoinCode">
                <span class="join-code-icon" aria-hidden="true">
                  <Link2 class="h-[15px] w-[15px]" />
                </span>
                <input
                  id="join-code-input"
                  ref="joinCodeInputRef"
                  v-model="joinCode"
                  type="text"
                  :placeholder="SAMPLE_ROOM_LINK"
                  @input="joinError = null"
                />
                <button
                  type="button"
                  class="join-paste-btn"
                  :class="{ copied: pastedFeedback }"
                  @click.stop="handlePasteJoinCode"
                >
                  <ClipboardPaste v-if="!pastedFeedback" class="h-3 w-3" aria-hidden="true" />
                  <span>{{ pastedFeedback ? "Đã dán" : "Dán" }}</span>
                </button>
              </div>
              <p v-if="joinError" role="alert" class="text-xs text-[var(--danger)]">
                {{ joinError }}
              </p>
            </div>

            <div class="join-field">
              <label class="join-label" for="join-display-name">
                Tên hiển thị của bạn
                <span class="join-required" aria-hidden="true">*</span>
              </label>
              <input
                id="join-display-name"
                v-model="joinDisplayName"
                class="join-name-input"
                type="text"
                required
                placeholder="Nhập tên hiển thị..."
              />
            </div>

            <div class="join-field">
              <span class="join-label">Màu con trỏ chuột trên Canvas</span>
              <div class="join-color-grid" role="group" aria-label="Màu con trỏ chuột trên Canvas">
                <button
                  v-for="chip in CURSOR_COLORS"
                  :key="chip.color"
                  type="button"
                  class="join-color-chip"
                  :class="{ active: selectedCursorColor === chip.color }"
                  :aria-pressed="selectedCursorColor === chip.color"
                  :style="{ '--chip-color': chip.color, '--chip-bg': chip.bg }"
                  @click="selectedCursorColor = chip.color"
                >
                  <span class="join-color-dot" aria-hidden="true" />
                  <span>{{ chip.label }}</span>
                </button>
              </div>
            </div>
          </div>

          <div class="join-foot">
            <button type="button" class="join-btn-cancel" @click="closeJoinModal">Hủy</button>
            <button type="submit" class="join-btn-submit">Tham gia phòng</button>
          </div>
        </form>
      </div>
    </div>

    <!-- Modal 3: Quản lý quyền truy cập -->
    <div v-if="modalAccessOpen" class="modal-backdrop" @click.self="closeAccessModal">
      <div
        class="modal-card access-dialog"
        role="dialog"
        aria-modal="true"
        aria-labelledby="modal-access-title"
      >
        <div class="access-head">
          <div class="access-title-wrap">
            <span id="modal-access-title" class="text-[17px] font-bold">
              Quản lý quyền truy cập
            </span>
            <span class="access-live">
              <span class="status-dot" />
              Trực tuyến
            </span>
          </div>
          <button type="button" class="access-close" aria-label="Đóng" @click="closeAccessModal">
            <X class="h-4 w-4" />
          </button>
        </div>

        <div class="access-body">
          <div class="text-[12.5px] text-[var(--text-secondary)]">
            Đường dẫn phòng P2P · Space: <strong>{{ activeAccessSpace }}</strong> (Người mới mặc
            định: View)
          </div>

          <div class="access-link-row">
            <input
              :value="accessRoomLink"
              class="access-link-input"
              type="text"
              readonly
              aria-label="Đường dẫn phòng P2P"
            />
            <button type="button" class="access-copy-btn" @click="handleCopyAccessLink">
              Sao chép
            </button>
          </div>

          <div class="access-members-box">
            <div class="access-members-label">
              THÀNH VIÊN TRONG PHÒNG ({{ roomMembers.length }})
            </div>

            <div>
              <div v-for="member in roomMembers" :key="member.id" class="member-row">
                <div class="member-left">
                  <span class="member-avatar" :style="{ backgroundColor: member.color }">
                    {{ member.initials }}
                  </span>
                  <div class="min-w-0">
                    <div class="member-name">
                      {{ member.name }}
                      <span v-if="member.tag" class="role-badge member-tag">
                        {{ member.tag }}
                      </span>
                    </div>
                    <div class="member-sub">{{ member.sub }}</div>
                  </div>
                </div>

                <div class="member-actions">
                  <span v-if="member.role === 'owner'" class="role-badge">
                    {{ member.badge }}
                  </span>
                  <template v-else>
                    <div class="w-[82px]">
                      <FlatSelect
                        :model-value="member.role"
                        :options="ROLE_OPTIONS"
                        size="sm"
                        :aria-label="`Quyền của ${member.name}`"
                        @change="(val: string) => handleRoleChange(member.id, val)"
                      />
                    </div>
                    <button
                      type="button"
                      class="member-kick-btn"
                      @click="handleKickMember(member.id)"
                    >
                      Mời ra
                    </button>
                  </template>
                </div>
              </div>
            </div>
          </div>

          <button type="button" class="access-close-room" @click="handleCloseRoom">
            Đóng phòng P2P
          </button>
        </div>
      </div>
    </div>
  </div>
</template>

<style scoped>
.workspace-shell {
  height: 100dvh;
  width: 100%;
  background: var(--bg-app);
  color: var(--text-primary);
  overflow: hidden;
  display: flex;
  flex-direction: column;
}

/* Topbar */
.topbar {
  height: 52px;
  padding: 0 16px;
  border-bottom: 1px solid var(--border-default);
  display: grid;
  grid-template-columns: auto minmax(220px, 380px) auto;
  align-items: center;
  gap: 16px;
  background: var(--bg-app);
  flex-shrink: 0;
}

.topbar-left {
  display: flex;
  align-items: center;
  gap: 14px;
  min-width: 0;
}

.brand {
  display: flex;
  align-items: center;
  gap: 9px;
  min-width: 0;
}

.brand-title {
  font-size: 13.5px;
  font-weight: 600;
  letter-spacing: -0.015em;
  line-height: 1.2;
}

.search-box {
  width: 100%;
  height: 34px;
  border: 1px solid var(--border-default);
  border-radius: 8px;
  background: var(--bg-canvas);
  padding: 0 8px 0 11px;
  display: flex;
  align-items: center;
  gap: 8px;
}

.search-box:focus-within {
  background: var(--bg-app);
  border-color: var(--border-strong);
}

.search-box input {
  flex: 1;
  min-width: 0;
  border: 0;
  background: transparent;
  outline: none;
  font-size: 13px;
  color: var(--text-primary);
}

.search-box input::placeholder {
  color: var(--text-secondary);
}

.kbd {
  font-size: 11px;
  color: var(--text-secondary);
  background: var(--bg-app);
  border: 1px solid var(--border-default);
  border-radius: 5px;
  padding: 2px 6px;
  font-family: ui-monospace, SFMono-Regular, Menlo, monospace;
  flex-shrink: 0;
}

.actions {
  display: flex;
  align-items: center;
  justify-self: end;
  gap: 8px;
  flex-shrink: 0;
}

.icon-btn {
  position: relative;
  height: 32px;
  width: 32px;
  padding: 0;
  border-radius: 6px;
  border: 0;
  background: transparent;
  color: var(--text-secondary);
  display: inline-flex;
  align-items: center;
  justify-content: center;
  cursor: pointer;
  white-space: nowrap;
}

.icon-btn:hover {
  background: var(--bg-surface);
  color: var(--text-primary);
}

.icon-btn::after {
  content: attr(data-tooltip);
  position: absolute;
  top: calc(100% + 7px);
  left: 50%;
  transform: translateX(-50%) translateY(-2px);
  padding: 4px 8px;
  border-radius: 6px;
  background: var(--primary);
  color: var(--primary-fg);
  font-size: 11px;
  font-weight: 500;
  white-space: nowrap;
  pointer-events: none;
  opacity: 0;
  transition:
    opacity 130ms ease,
    transform 130ms ease;
  z-index: 30;
}

.icon-btn:hover::after,
.icon-btn:focus-visible::after {
  opacity: 1;
  transform: translateX(-50%) translateY(0);
}

.icon-btn.primary {
  background: var(--primary);
  border: 1px solid var(--primary);
  color: var(--primary-fg);
  box-shadow: 0 1px 2px rgba(9, 9, 11, 0.12);
}

.icon-btn.primary:hover {
  opacity: 0.9;
  color: var(--primary-fg);
}

/* Main Content */
.workspace-main {
  flex: 1;
  min-width: 0;
  overflow: auto;
}

.content {
  flex: 1;
  padding: 24px 28px;
  display: flex;
  flex-direction: column;
  gap: 18px;
}

.page-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 16px;
  flex-wrap: wrap;
}

.page-title {
  margin: 0;
  font-size: 20px;
  font-weight: 600;
  letter-spacing: -0.02em;
  line-height: 1.25;
}

.page-meta {
  margin: 3px 0 0;
  font-size: 12.5px;
  color: var(--text-secondary);
  font-variant-numeric: tabular-nums;
}

.toolbar-right {
  display: flex;
  align-items: center;
  gap: 8px;
}

.filter-tabs,
.seg {
  display: inline-flex;
  align-items: center;
  gap: 2px;
  padding: 2px;
  border-radius: 8px;
  border: 1px solid var(--border-default);
  background: var(--bg-canvas);
}

.filter-tab,
.seg button {
  display: inline-flex;
  align-items: center;
  padding: 4px 10px;
  border-radius: 6px;
  border: 0;
  background: transparent;
  color: var(--text-secondary);
  font-size: 12.5px;
  font-weight: 500;
  cursor: pointer;
  white-space: nowrap;
  transition:
    background-color 140ms ease,
    color 140ms ease;
}

.seg button {
  font-size: 12px;
  padding: 4px 9px;
}

.filter-tab:hover,
.seg button:hover {
  color: var(--text-primary);
}

.filter-tab.active,
.seg button.active {
  background: var(--bg-app);
  color: var(--text-primary);
  box-shadow: 0 1px 2px rgba(0, 0, 0, 0.06);
}

/* Team Space Grid */
.space-grid {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  align-items: start;
  gap: 14px;
}

.space-node {
  border: 1px solid var(--border-default);
  border-radius: 12px;
  background: var(--bg-app);
  overflow: hidden;
  display: flex;
  flex-direction: column;
}

.space-header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  padding: 11px 14px;
  background: var(--bg-canvas);
  border-bottom: 1px solid var(--border-default);
  cursor: pointer;
  user-select: none;
}

.space-header:hover {
  background: var(--bg-surface);
}

.space-header-left {
  display: flex;
  align-items: center;
  gap: 8px;
  min-width: 0;
}

.space-chevron {
  width: 14px;
  height: 14px;
  color: var(--text-secondary);
  display: inline-flex;
  align-items: center;
  justify-content: center;
  flex-shrink: 0;
  transition: transform 120ms ease;
}

.space-node.collapsed .space-chevron {
  transform: rotate(-90deg);
}

.space-box {
  width: 20px;
  height: 20px;
  border-radius: 5px;
  border: 1px solid var(--border-default);
  background: var(--bg-app);
  color: var(--text-primary);
  display: grid;
  place-items: center;
  flex-shrink: 0;
}

.space-title {
  font-size: 13.5px;
  font-weight: 600;
  color: var(--text-primary);
}

.space-meta-inline {
  font-size: 11.5px;
  color: var(--text-secondary);
  font-variant-numeric: tabular-nums;
}

.space-header-actions {
  display: inline-flex;
  align-items: center;
  gap: 2px;
  flex-shrink: 0;
}

.space-add-btn,
.space-gear {
  width: 26px;
  height: 26px;
  border: 0;
  background: transparent;
  color: var(--text-secondary);
  border-radius: 6px;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  cursor: pointer;
}

.space-add-btn:hover,
.space-gear:hover {
  background: var(--bg-app);
  color: var(--text-primary);
}

.space-children {
  padding: 6px;
  display: flex;
  flex-direction: column;
  gap: 2px;
}

.space-children--grid {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(240px, 1fr));
  gap: 14px;
  padding: 12px 14px 16px;
}

.space-node.collapsed .space-children,
.space-node.collapsed .space-children--grid {
  display: none;
}

.space-node.collapsed .space-header {
  border-bottom: 0;
}

.space-doc-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
  padding: 8px 10px;
  border-radius: 6px;
  font-size: 13px;
  color: var(--text-primary);
  cursor: pointer;
}

.space-doc-row:hover {
  background: var(--bg-surface);
}

.space-doc-right {
  display: inline-flex;
  align-items: center;
  gap: 10px;
  flex-shrink: 0;
}

/* Table */
.table-wrap {
  border: 1px solid var(--border-default);
  border-radius: 12px;
  overflow-x: auto;
  background: var(--bg-app);
  box-shadow: 0 1px 2px rgba(9, 9, 11, 0.03);
}

table {
  width: 100%;
  border-collapse: collapse;
  font-size: 13px;
}

th {
  text-align: left;
  font-size: 11.5px;
  font-weight: 500;
  color: var(--text-secondary);
  background: var(--bg-surface);
  padding: 10px 16px;
  border-bottom: 1px solid var(--border-default);
}

td {
  padding: 12px 16px;
  border-bottom: 1px solid var(--bg-canvas);
  color: var(--text-primary);
  vertical-align: middle;
  white-space: nowrap;
}

tbody tr:last-child td {
  border-bottom: 0;
}

tbody tr {
  cursor: pointer;
  transition: background-color 120ms ease;
}

tbody tr:hover {
  background: var(--bg-surface);
}

.file-cell {
  display: flex;
  align-items: center;
  gap: 10px;
  min-width: 0;
}

.file-icon {
  width: 24px;
  height: 24px;
  border-radius: 6px;
  border: 1px solid var(--border-default);
  background: var(--bg-canvas);
  color: var(--text-secondary);
  display: grid;
  place-items: center;
  flex-shrink: 0;
}

.file-name {
  font-weight: 500;
  letter-spacing: -0.01em;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.space-tag {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  color: var(--text-secondary);
  font-size: 12.5px;
}

.role-badge {
  display: inline-flex;
  align-items: center;
  padding: 2px 8px;
  border-radius: 999px;
  font-size: 11.5px;
  font-weight: 500;
  border: 1px solid var(--border-default);
  background: var(--bg-canvas);
  color: var(--text-secondary);
}

.role-badge.edit {
  background: var(--accent-soft);
  border-color: color-mix(in srgb, var(--accent-primary) 28%, transparent);
  color: var(--accent-primary);
}

.peer {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  font-size: 12.5px;
  color: var(--text-secondary);
  font-variant-numeric: tabular-nums;
}

.peer.live {
  color: var(--success);
  font-weight: 500;
}

.peer-dot {
  width: 7px;
  height: 7px;
  border-radius: 999px;
  background: var(--border-strong);
}

.peer.live .peer-dot,
.status-dot {
  width: 6px;
  height: 6px;
  border-radius: 999px;
  background: var(--success);
}

.updated-cell {
  color: var(--text-secondary);
  font-size: 12.5px;
  font-variant-numeric: tabular-nums;
}

/* Grid */
.grid-view {
  display: grid;
  grid-template-columns: repeat(3, minmax(0, 1fr));
  gap: 14px;
}

.board-card {
  border: 1px solid var(--border-default);
  border-radius: 12px;
  background: var(--bg-app);
  overflow: hidden;
  cursor: pointer;
  transition:
    border-color 140ms ease,
    transform 140ms ease,
    box-shadow 140ms ease;
}

.board-card:hover {
  border-color: var(--border-strong);
  transform: translateY(-1px);
  box-shadow: 0 8px 20px -12px rgba(9, 9, 11, 0.14);
}

.board-preview {
  height: 112px;
  background:
    radial-gradient(circle at 1px 1px, var(--canvas-grid) 1px, transparent 0),
    linear-gradient(180deg, var(--bg-surface) 0%, var(--bg-canvas) 100%);
  background-size:
    16px 16px,
    100% 100%;
  border-bottom: 1px solid var(--border-default);
  padding: 14px;
  display: flex;
  align-items: center;
  justify-content: center;
}

.wire-mock {
  width: 100%;
  height: 100%;
  border-radius: 6px;
  background: var(--bg-app);
  border: 1px solid var(--border-default);
  padding: 8px 10px;
  display: flex;
  flex-direction: column;
  gap: 6px;
}

.wire-bar {
  height: 6px;
  width: 46%;
  border-radius: 999px;
  background: var(--border-default);
}

.wire-cols {
  display: grid;
  grid-template-columns: 1.4fr 1fr;
  gap: 6px;
  flex: 1;
}

.wire-box {
  border-radius: 4px;
  background: var(--bg-canvas);
  border: 1px dashed var(--border-strong);
}

.board-body {
  padding: 12px 14px;
  display: flex;
  flex-direction: column;
  gap: 8px;
}

.board-top {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
}

.board-foot {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  font-size: 12px;
  color: var(--text-secondary);
}

/* Empty State */
.empty-state {
  border: 1px solid var(--border-default);
  border-radius: 12px;
  padding: 56px 24px;
  text-align: center;
  background: linear-gradient(180deg, var(--bg-app) 0%, var(--bg-surface) 100%);
}

.empty-title {
  font-size: 14px;
  font-weight: 600;
  color: var(--text-primary);
}

.empty-desc {
  margin-top: 6px;
  font-size: 13px;
  color: var(--text-secondary);
}

/* Modals */
.modal-backdrop {
  position: fixed;
  inset: 0;
  z-index: 50;
  display: flex;
  align-items: center;
  justify-content: center;
  background: rgba(9, 9, 11, 0.28);
  padding: 16px;
}

.modal-card {
  border: 1px solid var(--border-default);
  border-radius: 16px;
  background: var(--bg-elevated);
  color: var(--text-primary);
  box-shadow: 0 24px 60px rgba(9, 9, 11, 0.22);
  max-width: 100%;
}

.modal-card--sm {
  width: 420px;
}

.modal-body {
  padding: 20px;
  display: flex;
  flex-direction: column;
  gap: 14px;
}

.modal-title-sm {
  font-size: 15px;
  font-weight: 600;
}

.modal-field-label {
  font-size: 12px;
  font-weight: 500;
  color: var(--text-secondary);
  display: flex;
  flex-direction: column;
  gap: 6px;
}

.modal-input {
  height: 36px;
  border: 1px solid var(--border-default);
  border-radius: 8px;
  padding: 0 11px;
  font-size: 13px;
  color: var(--text-primary);
  background: var(--bg-app);
  outline: none;
}

.modal-input:focus {
  border-color: var(--accent-primary);
}

.modal-actions {
  display: flex;
  justify-content: flex-end;
  gap: 8px;
  margin-top: 4px;
}

.modal-btn {
  height: 32px;
  min-width: 72px;
  padding: 0 14px;
  border-radius: 6px;
  border: 1px solid var(--border-default);
  background: var(--bg-app);
  color: var(--text-primary);
  font-size: 12.5px;
  font-weight: 500;
  cursor: pointer;
}

.modal-btn:hover {
  background: var(--bg-surface);
}

.modal-btn.primary {
  background: var(--primary);
  border-color: var(--primary);
  color: var(--primary-fg);
}

.modal-btn.primary:hover {
  opacity: 0.9;
}

/* Join P2P Modal */
.join-dialog {
  width: 480px;
}

.join-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  padding: 18px 22px 16px;
  border-bottom: 1px solid var(--border-default);
}

.join-title {
  font-size: 17px;
  font-weight: 700;
  letter-spacing: -0.015em;
}

.join-body {
  padding: 20px 22px;
  display: flex;
  flex-direction: column;
  gap: 18px;
}

.join-field {
  display: flex;
  flex-direction: column;
  gap: 8px;
}

.join-label {
  font-size: 13px;
  font-weight: 500;
  display: inline-flex;
  align-items: center;
  gap: 3px;
}

.join-required {
  color: var(--danger);
  font-weight: 600;
}

.join-code-wrap {
  height: 44px;
  padding: 0 6px 0 12px;
  border: 1.5px solid var(--border-default);
  border-radius: 10px;
  background: var(--bg-app);
  display: flex;
  align-items: center;
  gap: 8px;
  cursor: text;
  transition:
    border-color 150ms ease,
    box-shadow 150ms ease;
}

.join-code-wrap:focus-within {
  border-color: var(--accent-primary);
  box-shadow: 0 0 0 3px var(--accent-soft);
}

.join-code-icon {
  color: var(--text-secondary);
  display: inline-flex;
  align-items: center;
  flex-shrink: 0;
}

.join-code-wrap:focus-within .join-code-icon {
  color: var(--accent-primary);
}

.join-code-wrap input {
  flex: 1;
  min-width: 0;
  height: 100%;
  border: 0;
  background: transparent;
  padding: 0;
  font-size: 14px;
  color: var(--text-primary);
  outline: none;
}

.join-paste-btn {
  height: 30px;
  padding: 0 10px;
  border: 1px solid var(--border-default);
  border-radius: 7px;
  background: var(--bg-canvas);
  color: var(--text-secondary);
  font-size: 12.5px;
  font-weight: 600;
  display: inline-flex;
  align-items: center;
  gap: 5px;
  cursor: pointer;
  flex-shrink: 0;
}

.join-paste-btn:hover {
  background: var(--accent-soft);
  border-color: color-mix(in srgb, var(--accent-primary) 40%, transparent);
  color: var(--accent-primary);
}

.join-paste-btn.copied {
  background: var(--success-soft);
  border-color: color-mix(in srgb, var(--success) 45%, transparent);
  color: var(--success);
}

.join-name-input {
  width: 100%;
  height: 44px;
  padding: 0 14px;
  border: 1.5px solid var(--border-default);
  border-radius: 10px;
  background: var(--bg-app);
  font-size: 14px;
  color: var(--text-primary);
  outline: none;
  transition:
    border-color 150ms ease,
    box-shadow 150ms ease;
}

.join-name-input:focus {
  border-color: var(--accent-primary);
  box-shadow: 0 0 0 3px var(--accent-soft);
}

.join-color-grid {
  display: grid;
  grid-template-columns: repeat(4, minmax(0, 1fr));
  gap: 8px;
}

.join-color-chip {
  height: 40px;
  padding: 0 10px;
  border: 1.5px solid var(--border-default);
  border-radius: 10px;
  background: var(--bg-app);
  color: var(--text-secondary);
  font-size: 13px;
  font-weight: 500;
  display: inline-flex;
  align-items: center;
  gap: 7px;
  cursor: pointer;
  white-space: nowrap;
}

.join-color-chip:hover {
  border-color: var(--border-strong);
  color: var(--text-primary);
}

.join-color-chip.active {
  border-color: var(--chip-color);
  background: var(--chip-bg);
  color: var(--text-primary);
  font-weight: 600;
}

.join-color-dot {
  width: 12px;
  height: 12px;
  border-radius: 999px;
  background: var(--chip-color);
  flex-shrink: 0;
}

.join-foot {
  padding: 14px 22px 18px;
  border-top: 1px solid var(--border-default);
  display: flex;
  justify-content: flex-end;
  gap: 10px;
}

.join-btn-cancel {
  height: 40px;
  padding: 0 18px;
  border: 1px solid var(--border-default);
  border-radius: 10px;
  background: var(--bg-app);
  color: var(--text-primary);
  font-size: 13.5px;
  font-weight: 500;
  cursor: pointer;
}

.join-btn-cancel:hover {
  background: var(--bg-surface);
}

.join-btn-submit {
  height: 40px;
  padding: 0 20px;
  border: 0;
  border-radius: 10px;
  background: var(--primary);
  color: var(--primary-fg);
  font-size: 13.5px;
  font-weight: 600;
  cursor: pointer;
}

.join-btn-submit:hover {
  opacity: 0.9;
}

/* Access Dialog */
.access-dialog {
  width: 500px;
}

.access-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
  padding: 18px 20px 12px;
}

.access-title-wrap {
  display: flex;
  align-items: center;
  gap: 10px;
  flex-wrap: wrap;
}

.access-live {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  padding: 3px 10px;
  border-radius: 999px;
  font-size: 12px;
  font-weight: 500;
  background: var(--success-soft);
  color: var(--success);
}

.access-close {
  width: 30px;
  height: 30px;
  border: 0;
  background: transparent;
  color: var(--text-secondary);
  border-radius: 6px;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  cursor: pointer;
}

.access-close:hover {
  background: var(--bg-surface);
  color: var(--text-primary);
}

.access-body {
  padding: 0 20px 20px;
  display: flex;
  flex-direction: column;
  gap: 14px;
}

.access-link-row {
  display: flex;
  gap: 8px;
}

.access-link-input {
  flex: 1;
  min-width: 0;
  height: 38px;
  border: 1px solid var(--border-default);
  border-radius: 8px;
  background: var(--bg-canvas);
  padding: 0 12px;
  font-size: 13px;
  color: var(--text-secondary);
}

.access-copy-btn {
  height: 38px;
  padding: 0 16px;
  border-radius: 8px;
  border: 0;
  background: var(--primary);
  color: var(--primary-fg);
  font-size: 13px;
  font-weight: 500;
  cursor: pointer;
  flex-shrink: 0;
}

.access-members-box {
  border: 1px solid var(--border-default);
  border-radius: 12px;
  background: var(--bg-app);
  padding: 12px 14px;
  display: flex;
  flex-direction: column;
  gap: 10px;
}

.access-members-label {
  font-size: 11px;
  font-weight: 600;
  letter-spacing: 0.04em;
  color: var(--text-secondary);
}

.member-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
  padding: 6px 0;
  border-top: 1px solid var(--bg-canvas);
}

.member-row:first-child {
  border-top: 0;
  padding-top: 0;
}

.member-left {
  display: flex;
  align-items: center;
  gap: 10px;
  min-width: 0;
}

.member-avatar {
  width: 32px;
  height: 32px;
  border-radius: 999px;
  color: #ffffff;
  font-size: 11.5px;
  font-weight: 600;
  display: grid;
  place-items: center;
  flex-shrink: 0;
}

.member-name {
  font-size: 13px;
  font-weight: 600;
  color: var(--text-primary);
}

.member-tag {
  margin-left: 4px;
  background: var(--warning-soft);
  border-color: color-mix(in srgb, var(--warning) 35%, transparent);
  color: var(--warning);
}

.member-sub {
  font-size: 11.5px;
  color: var(--text-secondary);
}

.member-actions {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  flex-shrink: 0;
}

.member-kick-btn {
  height: 32px;
  padding: 0 10px;
  border: 1px solid var(--border-default);
  border-radius: 8px;
  background: var(--bg-app);
  color: var(--danger);
  font-size: 12px;
  font-weight: 500;
  cursor: pointer;
}

.member-kick-btn:hover {
  background: var(--danger-soft);
}

.access-close-room {
  width: 100%;
  height: 40px;
  border: 1px solid color-mix(in srgb, var(--danger) 40%, transparent);
  border-radius: 8px;
  background: var(--bg-app);
  color: var(--danger);
  font-size: 13.5px;
  font-weight: 600;
  cursor: pointer;
}

.access-close-room:hover {
  background: var(--danger-soft);
}

@media (max-width: 900px) {
  .topbar {
    grid-template-columns: 1fr auto;
    height: auto;
    padding: 12px 16px;
  }

  .search-box {
    grid-column: 1 / -1;
    order: 3;
  }

  .page-head {
    flex-direction: column;
    align-items: flex-start;
  }

  .space-grid,
  .grid-view {
    grid-template-columns: 1fr;
  }
}

@media (max-width: 520px) {
  .join-color-grid {
    grid-template-columns: repeat(2, minmax(0, 1fr));
  }
}
</style>
