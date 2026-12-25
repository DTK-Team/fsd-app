<script setup lang="ts">
import { ref } from "vue";
import { Plus, Search, UserPlus } from "lucide-vue-next";
import type { WorkspaceFilter, WorkspaceViewMode } from "../../composables/useBoards";

const FILTER_OPTIONS: readonly { value: WorkspaceFilter; label: string }[] = [
  { value: "all", label: "Tất cả" },
  { value: "solo", label: "Solo" },
  { value: "team", label: "Team" },
];

const VIEW_OPTIONS: readonly { value: WorkspaceViewMode; label: string }[] = [
  { value: "list", label: "List" },
  { value: "grid", label: "Grid" },
];

const props = defineProps<{
  searchQuery: string;
  creatingBoard: boolean;
  workspaceTitle: string;
  workspaceMeta: string;
  activeFilter: WorkspaceFilter;
  activeView: WorkspaceViewMode;
  filterCounts: Record<WorkspaceFilter, number>;
  workspaceTitles: Record<WorkspaceFilter, string>;
}>();

const emit = defineEmits<{
  (e: "update:searchQuery", value: string): void;
  (e: "update:activeFilter", value: WorkspaceFilter): void;
  (e: "update:activeView", value: WorkspaceViewMode): void;
  (e: "open-join"): void;
  (e: "create-solo"): void;
}>();

const searchInputRef = ref<HTMLInputElement | null>(null);

defineExpose({ focusSearch: () => searchInputRef.value?.focus() });

function getFilterTooltip(filter: WorkspaceFilter): string {
  return `${props.workspaceTitles[filter]} (${props.filterCounts[filter]})`;
}
</script>

<template>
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
        :value="searchQuery"
        type="text"
        placeholder="Tìm board hoặc .fsd..."
        aria-label="Tìm kiếm board hoặc tệp .fsd"
        @input="emit('update:searchQuery', ($event.target as HTMLInputElement).value)"
      />
      <span class="kbd">⌘K</span>
    </div>

    <div class="actions">
      <button
        type="button"
        class="icon-btn"
        data-tooltip="Tham gia"
        aria-label="Tham gia phòng P2P"
        @click="emit('open-join')"
      >
        <UserPlus class="h-[15px] w-[15px]" />
      </button>
      <button
        type="button"
        class="icon-btn primary"
        data-tooltip="Trang Solo mới"
        aria-label="Tạo trang Solo mới"
        :disabled="creatingBoard"
        @click="emit('create-solo')"
      >
        <Plus class="h-[15px] w-[15px]" />
      </button>
    </div>
  </header>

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
          @click="emit('update:activeFilter', opt.value)"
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
          @click="emit('update:activeView', opt.value)"
        >
          {{ opt.label }}
        </button>
      </div>
    </div>
  </div>
</template>

<style scoped>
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

.actions .icon-btn:last-child::after {
  left: auto;
  right: 0;
  transform: translateY(-2px);
}

.actions .icon-btn:last-child:hover::after,
.actions .icon-btn:last-child:focus-visible::after {
  transform: translateY(0);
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

.page-head {
  padding: 20px 28px 0;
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
    padding: 16px 16px 0;
    flex-direction: column;
    align-items: flex-start;
  }
}
</style>
