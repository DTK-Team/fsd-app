<script setup lang="ts">
import { nextTick, onBeforeUnmount, onMounted, ref } from "vue";
import { ChevronDown, FileText, RefreshCw, Trash2 } from "lucide-vue-next";
import type {
  WorkspaceBoardItem,
  WorkspaceFilter,
  WorkspaceViewMode,
} from "../../composables/useBoards";
import { formatRelativeTime } from "../../lib/format";
import { useLocale } from "../../composables/useLocale";

const { locale, t } = useLocale();

const PEER_COLORS = ["#18181b", "#047857", "#7c3aed", "#b45309", "#2563eb", "#db2777"] as const;

const props = defineProps<{
  loading: boolean;
  error: string | null;
  activeFilter: WorkspaceFilter;
  activeView: WorkspaceViewMode;
  filteredItems: readonly WorkspaceBoardItem[];
  ownerInitials: string;
}>();

const emit = defineEmits<{
  (e: "retry"): void;
  (e: "open-board", item: WorkspaceBoardItem, tabId?: string): void;
  (e: "rename-board", item: WorkspaceBoardItem, nextTitle: string): void;
  (e: "delete-board", item: WorkspaceBoardItem): void;
  (e: "open-access", item: WorkspaceBoardItem): void;
}>();

const expandedSheets = ref<Record<string, boolean>>({});
const nowMs = ref(Date.now());
let clockTimer: ReturnType<typeof setInterval> | null = null;

onMounted(() => {
  clockTimer = setInterval(() => {
    nowMs.value = Date.now();
  }, 30_000);
});

onBeforeUnmount(() => {
  if (clockTimer) clearInterval(clockTimer);
});
const editingBoardId = ref<string | null>(null);
const editingTitle = ref("");
const renameInputRef = ref<HTMLInputElement | HTMLInputElement[] | null>(null);
const isComposing = ref(false);

function toggleSheets(boardId: string): void {
  expandedSheets.value[boardId] = !expandedSheets.value[boardId];
}

function baseName(name: string): string {
  return name.replace(/\.fsd$/i, "");
}

function initialsFrom(name: string): string {
  const cleaned = name.trim().replace(/[^a-zA-Z0-9\p{L}\s]/gu, "");
  const parts = cleaned.split(/\s+/).filter(Boolean);
  if (parts.length >= 2) {
    return `${parts[0][0]}${parts[parts.length - 1][0]}`.toUpperCase();
  }
  return cleaned.slice(0, 2).toUpperCase() || "?";
}

function peerColor(peerId: string): string {
  if (peerId === "local") return "#18181b";
  let hash = 0;
  for (let i = 0; i < peerId.length; i += 1) {
    hash = (hash * 31 + peerId.charCodeAt(i)) >>> 0;
  }
  return PEER_COLORS[1 + (hash % (PEER_COLORS.length - 1))];
}

function itemAvatars(item: WorkspaceBoardItem): { initials: string; color: string }[] {
  const activePeers = (item.peers ?? []).filter((peer) => peer.role !== "kicked");
  if (activePeers.length > 0) {
    return activePeers.slice(0, 3).map((peer) => ({
      initials: initialsFrom(peer.displayName || peer.peerId),
      color: peerColor(peer.peerId),
    }));
  }
  return [{ initials: props.ownerInitials, color: "#18181b" }];
}

function roleDisplay(item: WorkspaceBoardItem): {
  label: string;
  tone: "owner" | "edit" | "view" | "kicked";
} {
  if (item.role === "Kicked") {
    return { label: t("home.kicked"), tone: "kicked" };
  }
  if (item.role === "Can view") {
    return { label: "View", tone: "view" };
  }
  if (item.isOwner) {
    return { label: t("home.owner"), tone: "owner" };
  }
  return { label: "Edit", tone: "edit" };
}

function startRename(item: WorkspaceBoardItem): void {
  editingBoardId.value = item.id;
  editingTitle.value = baseName(item.name);
  isComposing.value = false;
  void nextTick(() => {
    const input = Array.isArray(renameInputRef.value)
      ? renameInputRef.value[0]
      : renameInputRef.value;
    input?.focus();
    input?.select();
  });
}

function cancelRename(): void {
  editingBoardId.value = null;
  editingTitle.value = "";
  isComposing.value = false;
}

function commitRename(item: WorkspaceBoardItem): void {
  if (editingBoardId.value !== item.id) return;
  const nextTitle = editingTitle.value
    .trim()
    .replace(/\.fsd$/i, "")
    .trim();
  const currentBase = baseName(item.name).trim();
  cancelRename();
  if (nextTitle === currentBase) return;
  emit("rename-board", item, nextTitle);
}

function onItemKeydown(event: KeyboardEvent, item: WorkspaceBoardItem): void {
  if (event.target !== event.currentTarget) return;
  if (event.key === "Enter" || event.key === " ") {
    event.preventDefault();
    emit("open-board", item);
  }
}

function onRenameKeydown(event: KeyboardEvent, item: WorkspaceBoardItem): void {
  event.stopPropagation();
  if (event.isComposing || isComposing.value) return;
  if (event.key === "Enter") {
    event.preventDefault();
    commitRename(item);
  } else if (event.key === "Escape") {
    event.preventDefault();
    cancelRename();
  }
}

function tableColCount(): number {
  if (props.activeFilter === "solo") return 5;
  return 6;
}
</script>

<template>
  <!-- Loading -->
  <div v-if="loading" class="grid grid-cols-1 gap-4 sm:grid-cols-2 lg:grid-cols-3" aria-busy="true">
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
    class="flex items-center justify-between gap-3 rounded-xl border border-[var(--danger)] bg-[var(--danger-soft)] px-4 py-3 text-sm text-[var(--danger-text)]"
  >
    <span>{{ error }}</span>
    <button
      type="button"
      class="inline-flex cursor-pointer items-center gap-1.5 rounded-md border border-[var(--danger)] px-2.5 py-1 text-xs font-medium"
      @click="emit('retry')"
    >
      <RefreshCw class="h-3.5 w-3.5" />
      {{ t("home.retry") }}
    </button>
  </div>

  <!-- Empty -->
  <div
    v-else-if="filteredItems.length === 0"
    class="rounded-2xl border border-dashed border-[var(--border-default)] bg-[var(--bg-surface)]/50 px-6 py-12 text-center"
  >
    <p class="text-sm font-semibold text-[var(--text-primary)]">{{ t("home.emptyTitle") }}</p>
    <p class="mt-1 text-xs text-[var(--text-secondary)]">
      {{ t("home.emptyDesc") }}
    </p>
  </div>

  <!-- ==================== LIST VIEW (Frames 20, 21, 22) ==================== -->
  <div
    v-else-if="activeView === 'list'"
    class="flex max-h-full min-h-0 flex-col overflow-hidden rounded-2xl border border-[var(--border-default)] bg-[var(--bg-app)]"
  >
    <div class="min-h-0 flex-1 overflow-auto">
      <table class="w-full border-separate border-spacing-0 text-left text-[13px]">
        <thead>
          <tr>
            <th
              class="sticky top-0 z-10 border-b border-[var(--border-default)] bg-[var(--bg-surface)] px-5 py-3 text-[11.5px] font-semibold text-[var(--text-secondary)]"
            >
              {{ t("home.colFile") }}
            </th>
            <th
              class="sticky top-0 z-10 border-b border-[var(--border-default)] bg-[var(--bg-surface)] px-4 py-3 text-center text-[11.5px] font-semibold text-[var(--text-secondary)]"
            >
              {{ t("home.colSheets") }}
            </th>
            <th
              v-if="activeFilter === 'all'"
              class="sticky top-0 z-10 border-b border-[var(--border-default)] bg-[var(--bg-surface)] px-4 py-3 text-[11.5px] font-semibold text-[var(--text-secondary)]"
            >
              {{ t("home.colFolder") }}
            </th>
            <th
              class="sticky top-0 z-10 border-b border-[var(--border-default)] bg-[var(--bg-surface)] px-4 py-3 text-[11.5px] font-semibold text-[var(--text-secondary)]"
            >
              {{ t("home.colStatus") }}
            </th>
            <th
              v-if="activeFilter === 'team'"
              class="sticky top-0 z-10 border-b border-[var(--border-default)] bg-[var(--bg-surface)] px-4 py-3 text-[11.5px] font-semibold text-[var(--text-secondary)]"
            >
              {{ t("home.colRole") }}
            </th>
            <th
              class="sticky top-0 z-10 border-b border-[var(--border-default)] bg-[var(--bg-surface)] px-4 py-3 text-[11.5px] font-semibold text-[var(--text-secondary)]"
            >
              {{ t("home.colUpdated") }}
            </th>
            <th
              class="sticky top-0 z-10 w-12 border-b border-[var(--border-default)] bg-[var(--bg-surface)] px-4 py-3"
              :aria-label="t('home.actions')"
            />
          </tr>
        </thead>
        <tbody
          class="[&_tr:last-child>td]:border-b-0 [&_tr>td]:border-b [&_tr>td]:border-[var(--border-default)]/70"
        >
          <template v-for="item in filteredItems" :key="item.id">
            <tr
              tabindex="0"
              class="cursor-pointer transition hover:bg-[var(--bg-surface)]/65 focus-visible:bg-[var(--bg-surface)] focus-visible:outline-none"
              @click="emit('open-board', item)"
              @keydown="onItemKeydown($event, item)"
            >
              <!-- Tên file (.fsd) + nút mũi tên nhỏ mở danh sách sheet khi > 1 sheet -->
              <td class="px-5 py-3.5">
                <div class="flex items-start gap-3">
                  <span
                    class="mt-0.5 inline-flex h-9 w-9 shrink-0 items-center justify-center rounded-lg border"
                    :class="
                      item.space === 'team'
                        ? 'border-[var(--accent-primary)]/20 bg-[var(--accent-soft)] text-[var(--accent-primary)]'
                        : 'border-[var(--border-default)] bg-[var(--bg-surface)] text-[var(--text-secondary)]'
                    "
                  >
                    <FileText class="h-4 w-4" />
                  </span>

                  <div class="min-w-0">
                    <input
                      v-if="editingBoardId === item.id"
                      ref="renameInputRef"
                      v-model="editingTitle"
                      type="text"
                      :aria-label="t('home.renameFile')"
                      class="h-7 w-52 rounded-md border border-[var(--accent-primary)] bg-[var(--bg-app)] px-2 text-[13px] font-semibold text-[var(--text-primary)] outline-none ring-2 ring-[var(--accent-soft)]"
                      @click.stop
                      @compositionstart="isComposing = true"
                      @compositionend="isComposing = false"
                      @keydown="onRenameKeydown($event, item)"
                      @blur="commitRename(item)"
                    />
                    <div
                      v-else
                      class="truncate text-[13.5px] font-semibold text-[var(--text-primary)]"
                      :title="`${item.name} — ${t('home.renameHint')}`"
                      @dblclick.stop="startRename(item)"
                    >
                      {{ item.name }}
                    </div>

                    <!-- Nút mũi tên nhỏ ở dưới khi file có > 1 sheet -->
                    <button
                      v-if="item.tabs.length > 1"
                      type="button"
                      :aria-expanded="Boolean(expandedSheets[item.id])"
                      class="mt-1 inline-flex cursor-pointer items-center gap-1 rounded px-1.5 py-0.5 text-[11px] font-medium text-[var(--text-secondary)] transition hover:bg-[var(--bg-canvas)] hover:text-[var(--text-primary)]"
                      @click.stop="toggleSheets(item.id)"
                    >
                      <span>{{ item.tabs.length }} sheets</span>
                      <ChevronDown
                        class="h-3 w-3 transition-transform duration-150"
                        :class="expandedSheets[item.id] ? 'rotate-180' : ''"
                      />
                    </button>
                  </div>
                </div>
              </td>

              <!-- Số Sheet -->
              <td
                class="px-4 py-3.5 text-center text-[13px] font-semibold text-[var(--text-primary)] tabular-nums"
              >
                {{ item.tabs.length }}
              </td>

              <!-- Folder (chỉ hiện ở All files) -->
              <td
                v-if="activeFilter === 'all'"
                class="px-4 py-3.5 text-[12.5px] font-medium text-[var(--text-secondary)]"
              >
                {{ item.space === "team" ? t("home.teamSpace") : t("home.personal") }}
              </td>

              <!-- Trạng thái -->
              <td class="px-4 py-3.5">
                <div v-if="item.space === 'solo'" class="inline-flex items-center gap-2">
                  <span
                    class="inline-flex h-6 w-6 items-center justify-center rounded-full bg-[var(--bg-canvas)] text-[10px] font-semibold text-[var(--text-secondary)]"
                  >
                    {{ ownerInitials }}
                  </span>
                  <span class="text-xs text-[var(--text-secondary)]">{{ t("home.private") }}</span>
                </div>

                <button
                  v-else
                  type="button"
                  :title="t('home.manageAccess')"
                  class="inline-flex cursor-pointer items-center gap-2.5 rounded-lg px-1.5 py-1 transition hover:bg-[var(--bg-canvas)]"
                  @click.stop="emit('open-access', item)"
                >
                  <span class="flex items-center -space-x-1.5">
                    <span
                      v-for="(av, idx) in itemAvatars(item)"
                      :key="idx"
                      class="inline-flex h-6 w-6 items-center justify-center rounded-full border-2 border-[var(--bg-app)] text-[9.5px] font-semibold text-white"
                      :style="{ backgroundColor: av.color }"
                    >
                      {{ av.initials }}
                    </span>
                  </span>
                  <span
                    v-if="item.peersOnline > 0"
                    class="inline-flex items-center gap-1.5 rounded-full border border-[var(--success)]/30 bg-[var(--success-soft)] px-2.5 py-0.5 text-[11px] font-semibold text-[var(--success-text)]"
                  >
                    <span class="h-1.5 w-1.5 rounded-full bg-[var(--success)]" />
                    Online
                  </span>
                  <span
                    v-else
                    class="inline-flex items-center gap-1.5 rounded-full border border-[var(--border-default)] bg-[var(--bg-surface)] px-2.5 py-0.5 text-[11px] font-medium text-[var(--text-secondary)]"
                  >
                    <span class="h-1.5 w-1.5 rounded-full bg-[var(--text-secondary)]/60" />
                    Offline
                  </span>
                </button>
              </td>

              <!-- Quyền (chỉ hiện ở Team Space) -->
              <td v-if="activeFilter === 'team'" class="px-4 py-3.5 text-[12.5px]">
                <span
                  :class="
                    roleDisplay(item).tone === 'kicked'
                      ? 'font-semibold text-[var(--danger-text)]'
                      : roleDisplay(item).tone === 'owner'
                        ? 'font-bold text-[var(--text-primary)]'
                        : roleDisplay(item).tone === 'edit'
                          ? 'font-semibold text-[var(--accent-primary)]'
                          : 'font-medium text-[var(--text-secondary)]'
                  "
                >
                  {{ roleDisplay(item).label }}
                </span>
              </td>

              <!-- Cập nhật -->
              <td class="px-4 py-3.5 text-xs text-[var(--text-secondary)] tabular-nums">
                {{ formatRelativeTime(item.updatedAt, nowMs, locale) }}
              </td>

              <!-- Xóa -->
              <td class="px-4 py-3.5 text-right">
                <button
                  type="button"
                  :title="`${t('home.deletePrefix')} ${item.name}`"
                  :aria-label="`${t('home.deletePrefix')} ${item.name}`"
                  class="inline-flex h-8 w-8 cursor-pointer items-center justify-center rounded-lg text-[var(--text-secondary)] transition hover:bg-[var(--danger-soft)] hover:text-[var(--danger)]"
                  @click.stop="emit('delete-board', item)"
                >
                  <Trash2 class="h-4 w-4" />
                </button>
              </td>
            </tr>

            <!-- Sub-row: danh sách sheet khi bấm mũi tên nhỏ -->
            <tr
              v-if="item.tabs.length > 1 && expandedSheets[item.id]"
              class="bg-[var(--bg-surface)]/55"
            >
              <td :colspan="tableColCount()" class="px-5 py-2.5 pl-[68px]">
                <div class="flex flex-wrap items-center gap-2">
                  <button
                    v-for="tab in item.tabs"
                    :key="tab.id"
                    type="button"
                    class="inline-flex cursor-pointer items-center gap-1.5 rounded-lg border border-[var(--border-default)] bg-[var(--bg-app)] px-2.5 py-1.5 text-xs font-medium text-[var(--text-primary)] transition hover:border-[var(--accent-primary)]/50 hover:bg-[var(--accent-soft)]/50 hover:text-[var(--accent-primary)]"
                    @click.stop="emit('open-board', item, tab.id)"
                  >
                    <FileText class="h-3.5 w-3.5 text-[var(--text-secondary)]" />
                    <span>{{ tab.title }}</span>
                  </button>
                </div>
              </td>
            </tr>
          </template>
        </tbody>
      </table>
    </div>
  </div>

  <!-- ==================== GRID VIEW (Auto-designed) ==================== -->
  <div v-else class="min-h-0 flex-1 overflow-y-auto pb-2">
    <div class="grid grid-cols-1 gap-4 sm:grid-cols-2 lg:grid-cols-3">
      <div
        v-for="item in filteredItems"
        :key="item.id"
        role="button"
        tabindex="0"
        class="group flex flex-col overflow-hidden rounded-2xl border border-[var(--border-default)] bg-[var(--bg-app)] transition hover:border-[var(--border-strong)] hover:shadow-sm focus-visible:outline-2 focus-visible:outline-[var(--accent-primary)]"
        @click="emit('open-board', item)"
        @keydown="onItemKeydown($event, item)"
      >
        <!-- Minimal wireframe preview top -->
        <div
          class="relative flex h-28 items-center justify-center border-b border-[var(--border-default)]/70 p-4"
          :class="item.space === 'team' ? 'bg-[var(--accent-soft)]/35' : 'bg-[var(--bg-surface)]'"
        >
          <div
            class="w-36 rounded-lg border border-[var(--border-default)] bg-[var(--bg-app)] p-2.5 shadow-2xs transition duration-200 group-hover:-translate-y-0.5"
            aria-hidden="true"
          >
            <div
              class="h-2 w-14 rounded-full"
              :class="item.space === 'team' ? 'bg-[var(--accent-primary)]/70' : 'bg-zinc-700/70'"
            />
            <div class="mt-2 grid grid-cols-2 gap-1.5">
              <div class="h-8 rounded bg-[var(--bg-surface)]" />
              <div class="h-8 rounded bg-[var(--bg-surface)]" />
            </div>
          </div>

          <!-- Delete button top-right -->
          <button
            type="button"
            :title="`${t('home.deletePrefix')} ${item.name}`"
            :aria-label="`${t('home.deletePrefix')} ${item.name}`"
            class="absolute top-2.5 right-2.5 inline-flex h-7 w-7 cursor-pointer items-center justify-center rounded-lg bg-[var(--bg-app)]/90 text-[var(--text-secondary)] opacity-0 shadow-2xs transition group-hover:opacity-100 hover:bg-[var(--danger-soft)] hover:text-[var(--danger)] focus-visible:opacity-100"
            @click.stop="emit('delete-board', item)"
          >
            <Trash2 class="h-3.5 w-3.5" />
          </button>

          <!-- Sheet count badge top-left -->
          <span
            class="absolute top-2.5 left-2.5 rounded-md border border-[var(--border-default)] bg-[var(--bg-app)]/95 px-2 py-0.5 text-[11px] font-semibold text-[var(--text-secondary)] tabular-nums"
          >
            {{ item.tabs.length }} {{ item.tabs.length > 1 ? "sheets" : "sheet" }}
          </span>
        </div>

        <!-- Card body -->
        <div class="flex flex-1 flex-col justify-between gap-3 p-4">
          <div class="flex items-start justify-between gap-2">
            <div class="min-w-0 flex-1">
              <input
                v-if="editingBoardId === item.id"
                ref="renameInputRef"
                v-model="editingTitle"
                type="text"
                :aria-label="t('home.renameFile')"
                class="h-7 w-full rounded-md border border-[var(--accent-primary)] bg-[var(--bg-app)] px-2 text-[13px] font-semibold text-[var(--text-primary)] outline-none ring-2 ring-[var(--accent-soft)]"
                @click.stop
                @compositionstart="isComposing = true"
                @compositionend="isComposing = false"
                @keydown="onRenameKeydown($event, item)"
                @blur="commitRename(item)"
              />
              <div
                v-else
                class="truncate text-[13.5px] font-semibold text-[var(--text-primary)]"
                :title="`${item.name} — ${t('home.renameHint')}`"
                @dblclick.stop="startRename(item)"
              >
                {{ item.name }}
              </div>
              <p class="mt-0.5 text-[11.5px] text-[var(--text-secondary)] tabular-nums">
                {{ item.space === "team" ? t("home.teamSpace") : t("home.personal") }} ·
                {{ formatRelativeTime(item.updatedAt, nowMs, locale) }}
              </p>
            </div>

            <span
              v-if="activeFilter === 'team'"
              class="shrink-0 text-[11.5px]"
              :class="
                roleDisplay(item).tone === 'owner'
                  ? 'font-bold text-[var(--text-primary)]'
                  : roleDisplay(item).tone === 'edit'
                    ? 'font-semibold text-[var(--accent-primary)]'
                    : 'font-medium text-[var(--text-secondary)]'
              "
            >
              {{ roleDisplay(item).label }}
            </span>
          </div>

          <!-- Status footer row -->
          <div class="flex items-center justify-between gap-2">
            <div v-if="item.space === 'solo'" class="inline-flex items-center gap-2">
              <span
                class="inline-flex h-6 w-6 items-center justify-center rounded-full bg-[var(--bg-canvas)] text-[10px] font-semibold text-[var(--text-secondary)]"
              >
                {{ ownerInitials }}
              </span>
              <span class="text-xs text-[var(--text-secondary)]">{{ t("home.private") }}</span>
            </div>

            <button
              v-else
              type="button"
              :title="t('home.manageAccess')"
              class="inline-flex cursor-pointer items-center gap-2 rounded-lg px-1 py-0.5 transition hover:bg-[var(--bg-surface)]"
              @click.stop="emit('open-access', item)"
            >
              <span class="flex items-center -space-x-1.5">
                <span
                  v-for="(av, idx) in itemAvatars(item)"
                  :key="idx"
                  class="inline-flex h-6 w-6 items-center justify-center rounded-full border-2 border-[var(--bg-app)] text-[9.5px] font-semibold text-white"
                  :style="{ backgroundColor: av.color }"
                >
                  {{ av.initials }}
                </span>
              </span>
              <span
                v-if="item.peersOnline > 0"
                class="inline-flex items-center gap-1 rounded-full border border-[var(--success)]/30 bg-[var(--success-soft)] px-2 py-0.5 text-[11px] font-semibold text-[var(--success-text)]"
              >
                <span class="h-1.5 w-1.5 rounded-full bg-[var(--success)]" />
                Online
              </span>
              <span
                v-else
                class="inline-flex items-center gap-1 rounded-full border border-[var(--border-default)] bg-[var(--bg-surface)] px-2 py-0.5 text-[11px] font-medium text-[var(--text-secondary)]"
              >
                <span class="h-1.5 w-1.5 rounded-full bg-[var(--text-secondary)]/60" />
                Offline
              </span>
            </button>
          </div>
        </div>

        <!-- Nút mũi tên nhỏ ở đáy card khi file có > 1 sheet -->
        <div
          v-if="item.tabs.length > 1"
          class="border-t border-[var(--border-default)]/70 bg-[var(--bg-surface)]/55"
          @click.stop
        >
          <button
            type="button"
            :aria-expanded="Boolean(expandedSheets[item.id])"
            class="flex w-full cursor-pointer items-center justify-between px-4 py-2 text-[11.5px] font-medium text-[var(--text-secondary)] transition hover:bg-[var(--bg-surface)] hover:text-[var(--text-primary)]"
            @click="toggleSheets(item.id)"
          >
            <span>{{ t("home.selectSheet") }} ({{ item.tabs.length }})</span>
            <ChevronDown
              class="h-3.5 w-3.5 transition-transform duration-150"
              :class="expandedSheets[item.id] ? 'rotate-180' : ''"
            />
          </button>

          <div
            v-if="expandedSheets[item.id]"
            class="flex flex-col gap-1 border-t border-[var(--border-default)]/60 px-3 py-2"
          >
            <button
              v-for="tab in item.tabs"
              :key="tab.id"
              type="button"
              class="flex w-full cursor-pointer items-center gap-1.5 rounded-lg px-2.5 py-1.5 text-left text-xs font-medium text-[var(--text-primary)] transition hover:bg-[var(--bg-app)] hover:text-[var(--accent-primary)]"
              @click="emit('open-board', item, tab.id)"
            >
              <FileText class="h-3.5 w-3.5 shrink-0 text-[var(--text-secondary)]" />
              <span class="truncate">{{ tab.title }}</span>
            </button>
          </div>
        </div>
      </div>
    </div>
  </div>
</template>
