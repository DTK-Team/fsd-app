<script setup lang="ts">
import { nextTick, ref } from "vue";
import { ChevronLeft, LayoutGrid, List, Plus, Search, UserPlus, X } from "lucide-vue-next";
import type { WorkspaceFilter, WorkspaceViewMode } from "../../composables/useBoards";
import { useLocale } from "../../composables/useLocale";
import FolderIllustration, { type FolderAvatarItem } from "./FolderIllustration.vue";

const { t } = useLocale();

defineProps<{
  searchQuery: string;
  creatingBoard: boolean;
  activeFilter: WorkspaceFilter;
  activeView: WorkspaceViewMode;
  soloCount: number;
  soloSheetsCount: number;
  teamCount: number;
  teamSheetsCount: number;
  teamAvatars: readonly FolderAvatarItem[];
}>();

const emit = defineEmits<{
  (e: "update:searchQuery", value: string): void;
  (e: "update:activeFilter", value: WorkspaceFilter): void;
  (e: "update:activeView", value: WorkspaceViewMode): void;
  (e: "open-join"): void;
  (e: "create-solo"): void;
  (e: "create-team"): void;
}>();

const searchExpanded = ref(false);
const searchInputRef = ref<HTMLInputElement | null>(null);

function openSearch(): void {
  searchExpanded.value = true;
  void nextTick(() => searchInputRef.value?.focus());
}

function closeSearch(): void {
  emit("update:searchQuery", "");
  searchExpanded.value = false;
}

defineExpose({ focusSearch: openSearch });
</script>

<template>
  <header class="w-full px-10 pt-6">
    <!-- Top action row: Title/Back on left, Search + Join on right -->
    <div class="flex items-center justify-between gap-4">
      <div class="flex items-center gap-2.5">
        <template v-if="activeFilter === 'all'">
          <h1 class="text-[18px] font-bold tracking-[-0.02em] text-[var(--text-primary)]">
            {{ t("home.folders") }}
          </h1>
        </template>
        <template v-else>
          <button
            type="button"
            :aria-label="t('home.backHome')"
            class="inline-flex h-8 w-8 cursor-pointer items-center justify-center rounded-lg text-[var(--text-secondary)] transition hover:bg-[var(--text-primary)]/[0.06] hover:text-[var(--text-primary)] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--accent-primary)]"
            @click="emit('update:activeFilter', 'all')"
          >
            <ChevronLeft class="h-4 w-4" aria-hidden="true" />
          </button>
          <h1 class="text-[18px] font-bold tracking-[-0.02em] text-[var(--text-primary)]">
            {{ activeFilter === "solo" ? t("home.personal") : t("home.teamSpace") }}
          </h1>
        </template>
      </div>

      <div class="flex items-center gap-2.5">
        <!-- Expandable search -->
        <div
          v-if="searchExpanded || searchQuery"
          class="flex h-9 w-[240px] items-center gap-2 rounded-lg border border-[var(--border-default)] bg-[var(--bg-surface)] px-2.5 transition focus-within:border-[var(--border-strong)] focus-within:bg-[var(--bg-app)]"
        >
          <Search class="h-4 w-4 shrink-0 text-[var(--text-secondary)]" aria-hidden="true" />
          <input
            ref="searchInputRef"
            :value="searchQuery"
            type="text"
            :placeholder="t('home.searchPlaceholder')"
            :aria-label="t('home.searchLabel')"
            class="w-full min-w-0 bg-transparent text-[13px] text-[var(--text-primary)] outline-none placeholder:text-[var(--text-secondary)]/70"
            @input="emit('update:searchQuery', ($event.target as HTMLInputElement).value)"
            @keydown.escape="closeSearch"
          />
          <button
            type="button"
            aria-label="Đóng tìm kiếm"
            class="inline-flex h-5 w-5 shrink-0 cursor-pointer items-center justify-center rounded text-[var(--text-secondary)] hover:text-[var(--text-primary)]"
            @click="closeSearch"
          >
            <X class="h-3.5 w-3.5" />
          </button>
        </div>
        <button
          v-else
          type="button"
          title="Tìm kiếm (Ctrl+K)"
          aria-label="Tìm kiếm"
          class="inline-flex h-9 w-9 cursor-pointer items-center justify-center rounded-lg text-[var(--text-secondary)] transition hover:bg-[var(--bg-surface)] hover:text-[var(--text-primary)]"
          @click="openSearch"
        >
          <Search class="h-[18px] w-[18px]" />
        </button>

        <!-- Join P2P room button -->
        <button
          type="button"
          :title="t('home.joinRoom')"
          :aria-label="t('home.joinRoom')"
          class="inline-flex h-9 w-9 cursor-pointer items-center justify-center rounded-lg bg-[var(--primary)] text-[var(--primary-fg)] shadow-xs transition hover:opacity-90"
          @click="emit('open-join')"
        >
          <UserPlus class="h-[17px] w-[17px]" />
        </button>
      </div>
    </div>

    <!-- Homepage: 3 large folder cards (Frame 20) -->
    <div v-if="activeFilter === 'all'" class="mt-4 grid grid-cols-1 gap-6 md:grid-cols-3">
      <!-- Personal card -->
      <button
        type="button"
        class="group flex h-[230px] cursor-pointer flex-col items-center justify-center gap-4 rounded-2xl border border-[var(--border-default)] bg-[var(--bg-surface)]/75 p-6 transition hover:border-[var(--border-strong)] hover:bg-[var(--bg-surface)] hover:shadow-xs"
        @click="emit('update:activeFilter', 'solo')"
      >
        <div class="transition duration-200 group-hover:-translate-y-0.5">
          <FolderIllustration variant="personal" size="lg" />
        </div>
        <span class="text-[16px] font-bold tracking-[-0.01em] text-[var(--text-primary)]">
          {{ t("home.personal") }}
        </span>
      </button>

      <!-- Team Space card -->
      <button
        type="button"
        class="group flex h-[230px] cursor-pointer flex-col items-center justify-center gap-4 rounded-2xl border border-[var(--border-default)] bg-[var(--bg-surface)]/75 p-6 transition hover:border-[var(--border-strong)] hover:bg-[var(--bg-surface)] hover:shadow-xs"
        @click="emit('update:activeFilter', 'team')"
      >
        <div class="transition duration-200 group-hover:-translate-y-0.5">
          <FolderIllustration variant="team" size="lg" />
        </div>
        <span class="text-[16px] font-bold tracking-[-0.01em] text-[var(--text-primary)]">
          {{ t("home.teamSpace") }}
        </span>
      </button>

      <!-- Create new board card -->
      <button
        type="button"
        :disabled="creatingBoard"
        class="group flex h-[230px] cursor-pointer flex-col items-center justify-center gap-4 rounded-2xl border-[1.5px] border-dashed border-[var(--border-strong)] bg-[var(--bg-surface)]/45 p-6 transition hover:border-[var(--accent-primary)]/60 hover:bg-[var(--accent-soft)]/30 disabled:cursor-not-allowed disabled:opacity-60"
        @click="emit('create-solo')"
      >
        <span
          class="inline-flex h-14 w-14 items-center justify-center rounded-full border border-[var(--accent-primary)]/25 bg-[var(--accent-soft)] text-[var(--accent-primary)] transition group-hover:scale-105"
        >
          <Plus class="h-7 w-7" :stroke-width="2" />
        </span>
        <span class="text-[16px] font-bold tracking-[-0.01em] text-[var(--text-primary)]">
          {{ creatingBoard ? t("home.creating") : t("home.createBoard") }}
        </span>
      </button>
    </div>

    <!-- Personal folder banner (Frame 21) -->
    <div
      v-else-if="activeFilter === 'solo'"
      class="mt-4 flex flex-wrap items-center justify-between gap-4 rounded-2xl border border-[var(--border-default)] bg-[var(--bg-surface)]/75 px-6 py-5"
    >
      <div class="flex items-center gap-4">
        <FolderIllustration variant="personal" size="sm" />
        <div>
          <h2 class="text-[16px] font-bold text-[var(--text-primary)]">Personal</h2>
          <p class="mt-0.5 text-xs text-[var(--text-secondary)] tabular-nums">
            {{ soloCount }} files · {{ soloSheetsCount }} sheets
          </p>
        </div>
      </div>

      <button
        type="button"
        :disabled="creatingBoard"
        class="inline-flex h-10 cursor-pointer items-center gap-2 rounded-xl bg-[var(--primary)] px-4 text-[13px] font-semibold text-[var(--primary-fg)] shadow-xs transition hover:opacity-90 disabled:cursor-not-allowed disabled:opacity-60"
        @click="emit('create-solo')"
      >
        <Plus class="h-4 w-4" />
        <span>{{ creatingBoard ? t("home.creating") : t("home.createBoard") }}</span>
      </button>
    </div>

    <!-- Team Space folder banner (Frame 22) -->
    <div
      v-else
      class="mt-4 flex flex-wrap items-center justify-between gap-4 rounded-2xl border border-[var(--border-default)] bg-[var(--bg-surface)]/75 px-6 py-5"
    >
      <div class="flex items-center gap-4">
        <FolderIllustration variant="team" size="sm" />
        <div>
          <h2 class="text-[16px] font-bold text-[var(--text-primary)]">Team Space</h2>
          <p class="mt-0.5 text-xs text-[var(--text-secondary)] tabular-nums">
            {{ teamCount }} files · {{ teamSheetsCount }} sheets
          </p>
        </div>
      </div>

      <div class="flex items-center gap-4">
        <div v-if="teamAvatars.length > 0" class="flex items-center -space-x-1.5">
          <span
            v-for="(av, idx) in teamAvatars.slice(0, 4)"
            :key="idx"
            class="inline-flex h-7 w-7 items-center justify-center rounded-full border-2 border-[var(--bg-app)] text-[10px] font-semibold text-white"
            :style="{ backgroundColor: av.color }"
          >
            {{ av.initials }}
          </span>
        </div>

        <button
          type="button"
          :disabled="creatingBoard"
          class="inline-flex h-10 cursor-pointer items-center gap-2 rounded-xl bg-[var(--primary)] px-4 text-[13px] font-semibold text-[var(--primary-fg)] shadow-xs transition hover:opacity-90 disabled:cursor-not-allowed disabled:opacity-60"
          @click="emit('create-team')"
        >
          <Plus class="h-4 w-4" />
          <span>{{ creatingBoard ? t("home.creating") : t("home.createBoard") }}</span>
        </button>
      </div>
    </div>

    <!-- Files section heading + List / Grid toggle -->
    <div class="mt-7 flex items-center justify-between gap-4">
      <h2 class="text-[16px] font-bold tracking-[-0.015em] text-[var(--text-primary)]">
        {{
          activeFilter === "all"
            ? t("home.allFiles")
            : activeFilter === "solo"
              ? t("home.personalFiles")
              : t("home.teamFiles")
        }}
      </h2>

      <div
        class="inline-flex items-center gap-0.5 rounded-lg border border-[var(--border-default)] bg-[var(--bg-surface)] p-0.5"
        role="group"
        aria-label="Chế độ hiển thị"
      >
        <button
          type="button"
          title="Dạng danh sách"
          aria-label="Dạng danh sách"
          :aria-pressed="activeView === 'list'"
          class="inline-flex h-7 w-8 cursor-pointer items-center justify-center rounded-md transition"
          :class="
            activeView === 'list'
              ? 'bg-[var(--bg-app)] text-[var(--text-primary)] shadow-2xs'
              : 'text-[var(--text-secondary)] hover:text-[var(--text-primary)]'
          "
          @click="emit('update:activeView', 'list')"
        >
          <List class="h-4 w-4" />
        </button>
        <button
          type="button"
          title="Dạng lưới"
          aria-label="Dạng lưới"
          :aria-pressed="activeView === 'grid'"
          class="inline-flex h-7 w-8 cursor-pointer items-center justify-center rounded-md transition"
          :class="
            activeView === 'grid'
              ? 'bg-[var(--bg-app)] text-[var(--text-primary)] shadow-2xs'
              : 'text-[var(--text-secondary)] hover:text-[var(--text-primary)]'
          "
          @click="emit('update:activeView', 'grid')"
        >
          <LayoutGrid class="h-4 w-4" />
        </button>
      </div>
    </div>
  </header>
</template>
