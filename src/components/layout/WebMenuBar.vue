<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref } from "vue";
import {
  Check,
  Copy,
  Download,
  FilePlus2,
  FolderOpen,
  Globe,
  Grid3x3,
  Keyboard,
  LogOut,
  Minus,
  Moon,
  Plug,
  Ruler,
  LayoutGrid,
  Map as MapIcon,
  Save,
  SaveAll,
  Square,
  Sun,
  X,
} from "lucide-vue-next";
import type { FileMenuAction } from "../../adapters/backendAdapter";
import { useTheme } from "../../composables/useTheme";
import { useLocale, type Locale } from "../../composables/useLocale";
import { useGrid, useRuler } from "../../composables/useViewport";
import { minimapVisible, quickBarVisible } from "../../composables/useCanvasPanels";

const { isDark, toggleTheme } = useTheme();
const { locale, setLocale, t } = useLocale();
const { gridVisible } = useGrid();
const { rulerVisible } = useRuler();

const props = withDefaults(
  defineProps<{
    hasActiveBoard: boolean;
    isDesktop: boolean;
    boardTitle?: string;
    mcpActive?: boolean;
  }>(),
  {
    boardTitle: undefined,
    mcpActive: false,
  }
);

const emit = defineEmits<{
  (e: "action", action: FileMenuAction): void;
}>();

type OpenMenu = "file" | "settings" | "view" | "preferences" | "language" | null;
const openMenu = ref<OpenMenu>(null);
const isMaximized = ref(false);
const barRef = ref<HTMLElement | null>(null);

const isMac =
  typeof navigator !== "undefined" &&
  /Mac|iPhone|iPad/.test(navigator.platform || navigator.userAgent);
const modKey = isMac ? "⌘" : "Ctrl+";
const shiftKey = isMac ? "⇧" : "Shift+";

const shortcuts = computed(() => ({
  new: `${modKey}N`,
  open: `${modKey}O`,
  save: `${modKey}S`,
  saveAs: `${modKey}${shiftKey}S`,
  export: `${modKey}E`,
  close: `${modKey}W`,
  exit: isMac ? "⌘Q" : "Alt+F4",
  help: `${modKey}/`,
}));

function invokeWindowCommand<T = unknown>(command: string): Promise<T | undefined> {
  const invoke = (
    globalThis as {
      __TAURI_INTERNALS__?: { invoke?: (cmd: string) => Promise<T> };
    }
  ).__TAURI_INTERNALS__?.invoke;
  if (!invoke) return Promise.resolve(undefined);
  return invoke(command).catch(() => undefined);
}

async function syncMaximizedState(): Promise<void> {
  if (!props.isDesktop) return;
  const result = await invokeWindowCommand<boolean>("window_is_maximized");
  if (typeof result === "boolean") {
    isMaximized.value = result;
  }
}

function handleDragStart(e: MouseEvent): void {
  if (!props.isDesktop || e.button !== 0 || e.detail > 1) return;
  openMenu.value = null;
  void invokeWindowCommand("window_start_dragging");
}

function handleMinimize(): void {
  openMenu.value = null;
  void invokeWindowCommand("window_minimize");
}

async function handleToggleMaximize(): Promise<void> {
  if (!props.isDesktop) return;
  openMenu.value = null;
  const next = await invokeWindowCommand<boolean>("window_toggle_maximize");
  if (typeof next === "boolean") {
    isMaximized.value = next;
  }
}

function handleCloseWindow(): void {
  openMenu.value = null;
  if (props.isDesktop) {
    void invokeWindowCommand("window_close");
  }
}

function toggleMenu(menu: Exclude<OpenMenu, null>): void {
  openMenu.value = openMenu.value === menu ? null : menu;
}

function chooseLocale(next: Locale): void {
  setLocale(next);
  openMenu.value = null;
}

function handleMenuHover(menu: "file" | "settings" | "view" | "preferences"): void {
  if (openMenu.value && openMenu.value !== menu && openMenu.value !== "language") {
    openMenu.value = menu;
  }
}

function trigger(action: FileMenuAction): void {
  openMenu.value = null;
  emit("action", action);
}

function handlePointerDown(e: MouseEvent): void {
  if (!openMenu.value) return;
  if (barRef.value?.contains(e.target as Node)) return;
  openMenu.value = null;
}

function handleKeydown(e: KeyboardEvent): void {
  if (openMenu.value && e.key === "Escape") {
    e.preventDefault();
    e.stopPropagation();
    openMenu.value = null;
  }
}

onMounted(() => {
  document.addEventListener("pointerdown", handlePointerDown);
  window.addEventListener("keydown", handleKeydown, true);
  window.addEventListener("resize", syncMaximizedState);
  void syncMaximizedState();
});

onBeforeUnmount(() => {
  document.removeEventListener("pointerdown", handlePointerDown);
  window.removeEventListener("keydown", handleKeydown, true);
  window.removeEventListener("resize", syncMaximizedState);
});
</script>

<template>
  <nav
    ref="barRef"
    aria-label="Thanh tiêu đề và menu ứng dụng"
    class="relative z-40 grid h-9 shrink-0 grid-cols-[1fr_auto_1fr] items-center border-b border-[var(--border-default)] bg-[var(--bg-surface)]/95 backdrop-blur-sm select-none"
  >
    <!-- Left: App Mark + Menu Items -->
    <div class="flex h-full min-w-0 items-center gap-0.5 pl-2.5">
      <div
        class="mr-1.5 flex shrink-0 items-center"
        @mousedown="handleDragStart"
        @dblclick="handleToggleMaximize"
      >
        <img
          :src="isDark ? '/brand/logo-dark.png' : '/brand/logo-light-bg.png'"
          alt="FSD"
          class="h-[18px] w-[18px] shrink-0 rounded-[5px] object-contain ring-1 ring-[var(--border-default)]"
        />
      </div>

      <span class="mr-1 h-3.5 w-px shrink-0 bg-[var(--border-default)]/90" aria-hidden="true" />

      <!-- File Menu -->
      <div class="relative flex h-full items-center">
        <button
          type="button"
          aria-haspopup="menu"
          :aria-expanded="openMenu === 'file'"
          class="inline-flex h-6.5 cursor-pointer items-center rounded-md px-2 text-[12px] font-medium tracking-[-0.005em] transition-colors focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--accent-primary)]"
          :class="
            openMenu === 'file'
              ? 'bg-[var(--text-primary)]/[0.08] text-[var(--text-primary)]'
              : 'text-[var(--text-secondary)] hover:bg-[var(--text-primary)]/[0.05] hover:text-[var(--text-primary)]'
          "
          @click="toggleMenu('file')"
          @mouseenter="handleMenuHover('file')"
        >
          {{ t("menu.file") }}
        </button>

        <Transition name="fsd-menu">
          <div
            v-if="openMenu === 'file'"
            role="menu"
            aria-label="File menu"
            class="absolute top-[calc(100%+2px)] left-0 w-60 origin-top-left rounded-xl border border-[var(--border-default)] bg-[var(--bg-elevated)] p-1 text-[12.5px] text-[var(--text-primary)] shadow-[0_14px_36px_-10px_rgba(9,9,11,0.18),0_2px_8px_-2px_rgba(9,9,11,0.06)] dark:shadow-[0_18px_40px_-10px_rgba(0,0,0,0.62)]"
          >
            <button
              type="button"
              role="menuitem"
              class="flex w-full cursor-pointer items-center justify-between gap-2 rounded-lg px-2.5 py-1.5 text-left transition-colors hover:bg-[var(--bg-surface)] focus-visible:bg-[var(--bg-surface)] focus-visible:outline-none"
              @click="trigger('new')"
            >
              <span class="inline-flex items-center gap-2">
                <FilePlus2 class="h-3.5 w-3.5 text-[var(--text-secondary)]" aria-hidden="true" />
                <span>{{ t("menu.new") }}</span>
              </span>
              <kbd class="fsd-menu-kbd">{{ shortcuts.new }}</kbd>
            </button>

            <button
              type="button"
              role="menuitem"
              class="flex w-full cursor-pointer items-center justify-between gap-2 rounded-lg px-2.5 py-1.5 text-left transition-colors hover:bg-[var(--bg-surface)] focus-visible:bg-[var(--bg-surface)] focus-visible:outline-none"
              @click="trigger('open')"
            >
              <span class="inline-flex items-center gap-2">
                <FolderOpen class="h-3.5 w-3.5 text-[var(--text-secondary)]" aria-hidden="true" />
                <span>{{ t("menu.open") }}</span>
              </span>
              <kbd class="fsd-menu-kbd">{{ shortcuts.open }}</kbd>
            </button>

            <div class="my-1 border-t border-[var(--border-default)]/75" role="separator" />

            <button
              type="button"
              role="menuitem"
              :disabled="!hasActiveBoard"
              class="flex w-full cursor-pointer items-center justify-between gap-2 rounded-lg px-2.5 py-1.5 text-left transition-colors hover:bg-[var(--bg-surface)] focus-visible:bg-[var(--bg-surface)] focus-visible:outline-none disabled:cursor-not-allowed disabled:opacity-40 disabled:hover:bg-transparent"
              @click="trigger('save')"
            >
              <span class="inline-flex items-center gap-2">
                <Save class="h-3.5 w-3.5 text-[var(--text-secondary)]" aria-hidden="true" />
                <span>{{ t("menu.save") }}</span>
              </span>
              <kbd class="fsd-menu-kbd">{{ shortcuts.save }}</kbd>
            </button>
            <button
              type="button"
              role="menuitem"
              :disabled="!hasActiveBoard"
              class="flex w-full cursor-pointer items-center justify-between gap-2 rounded-lg px-2.5 py-1.5 text-left transition-colors hover:bg-[var(--bg-surface)] focus-visible:bg-[var(--bg-surface)] focus-visible:outline-none disabled:cursor-not-allowed disabled:opacity-40 disabled:hover:bg-transparent"
              @click="trigger('save_as')"
            >
              <span class="inline-flex items-center gap-2">
                <SaveAll class="h-3.5 w-3.5 text-[var(--text-secondary)]" aria-hidden="true" />
                <span>{{ t("menu.saveAs") }}</span>
              </span>
              <kbd class="fsd-menu-kbd">{{ shortcuts.saveAs }}</kbd>
            </button>
            <button
              type="button"
              role="menuitem"
              :disabled="!hasActiveBoard"
              class="flex w-full cursor-pointer items-center justify-between gap-2 rounded-lg px-2.5 py-1.5 text-left transition-colors hover:bg-[var(--bg-surface)] focus-visible:bg-[var(--bg-surface)] focus-visible:outline-none disabled:cursor-not-allowed disabled:opacity-40 disabled:hover:bg-transparent"
              @click="trigger('export')"
            >
              <span class="inline-flex items-center gap-2">
                <Download class="h-3.5 w-3.5 text-[var(--text-secondary)]" aria-hidden="true" />
                <span>{{ t("menu.export") }}</span>
              </span>
              <kbd class="fsd-menu-kbd">{{ shortcuts.export }}</kbd>
            </button>

            <div class="my-1 border-t border-[var(--border-default)]/75" role="separator" />

            <button
              type="button"
              role="menuitem"
              :disabled="!hasActiveBoard"
              class="flex w-full cursor-pointer items-center justify-between gap-2 rounded-lg px-2.5 py-1.5 text-left transition-colors hover:bg-[var(--bg-surface)] focus-visible:bg-[var(--bg-surface)] focus-visible:outline-none disabled:cursor-not-allowed disabled:opacity-40 disabled:hover:bg-transparent"
              @click="trigger('close')"
            >
              <span class="inline-flex items-center gap-2">
                <X class="h-3.5 w-3.5 text-[var(--text-secondary)]" aria-hidden="true" />
                <span>{{ t("menu.closeBoard") }}</span>
              </span>
              <kbd class="fsd-menu-kbd">{{ shortcuts.close }}</kbd>
            </button>
            <button
              v-if="isDesktop"
              type="button"
              role="menuitem"
              class="flex w-full cursor-pointer items-center justify-between gap-2 rounded-lg px-2.5 py-1.5 text-left transition-colors hover:bg-[var(--danger-soft)] hover:text-[var(--danger-text)] focus-visible:bg-[var(--danger-soft)] focus-visible:text-[var(--danger-text)] focus-visible:outline-none"
              @click="handleCloseWindow"
            >
              <span class="inline-flex items-center gap-2">
                <LogOut class="h-3.5 w-3.5 opacity-80" aria-hidden="true" />
                <span>{{ t("menu.closeWindow") }}</span>
              </span>
              <kbd class="fsd-menu-kbd">{{ shortcuts.exit }}</kbd>
            </button>
          </div>
        </Transition>
      </div>

      <!-- Settings Menu -->
      <div class="relative flex h-full items-center">
        <button
          type="button"
          aria-haspopup="menu"
          :aria-expanded="openMenu === 'settings'"
          class="inline-flex h-6.5 cursor-pointer items-center rounded-md px-2 text-[12px] font-medium tracking-[-0.005em] transition-colors focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--accent-primary)]"
          :class="
            openMenu === 'settings'
              ? 'bg-[var(--text-primary)]/[0.08] text-[var(--text-primary)]'
              : 'text-[var(--text-secondary)] hover:bg-[var(--text-primary)]/[0.05] hover:text-[var(--text-primary)]'
          "
          @click="toggleMenu('settings')"
          @mouseenter="handleMenuHover('settings')"
        >
          {{ t("menu.settings") }}
        </button>

        <Transition name="fsd-menu">
          <div
            v-if="openMenu === 'settings'"
            role="menu"
            aria-label="Settings menu"
            class="absolute top-[calc(100%+2px)] left-0 w-60 origin-top-left rounded-xl border border-[var(--border-default)] bg-[var(--bg-elevated)] p-1 text-[12.5px] text-[var(--text-primary)] shadow-[0_14px_36px_-10px_rgba(9,9,11,0.18),0_2px_8px_-2px_rgba(9,9,11,0.06)] dark:shadow-[0_18px_40px_-10px_rgba(0,0,0,0.62)]"
          >
            <button
              type="button"
              role="menuitem"
              class="flex w-full cursor-pointer items-center justify-between gap-2 rounded-lg px-2.5 py-1.5 text-left transition-colors hover:bg-[var(--bg-surface)] focus-visible:bg-[var(--bg-surface)] focus-visible:outline-none"
              @click="trigger('shortcuts')"
            >
              <span class="inline-flex items-center gap-2">
                <Keyboard class="h-3.5 w-3.5 text-[var(--text-secondary)]" aria-hidden="true" />
                <span>{{ t("menu.shortcuts") }}</span>
              </span>
              <kbd class="fsd-menu-kbd">{{ shortcuts.help }}</kbd>
            </button>

            <div class="my-1 border-t border-[var(--border-default)]/75" role="separator" />

            <div class="px-2.5 py-1 text-[11px] font-medium text-[var(--text-secondary)]">
              {{ t("menu.language") }}
            </div>
            <button
              type="button"
              role="menuitemradio"
              :aria-checked="locale === 'vi'"
              class="flex w-full cursor-pointer items-center justify-between gap-2 rounded-lg px-2.5 py-1.5 text-left transition-colors hover:bg-[var(--bg-surface)] focus-visible:bg-[var(--bg-surface)] focus-visible:outline-none"
              @click="chooseLocale('vi')"
            >
              <span>Tiếng Việt</span>
              <Check
                v-if="locale === 'vi'"
                class="h-3.5 w-3.5 text-[var(--accent-primary)]"
                aria-hidden="true"
              />
            </button>
            <button
              type="button"
              role="menuitemradio"
              :aria-checked="locale === 'en'"
              class="flex w-full cursor-pointer items-center justify-between gap-2 rounded-lg px-2.5 py-1.5 text-left transition-colors hover:bg-[var(--bg-surface)] focus-visible:bg-[var(--bg-surface)] focus-visible:outline-none"
              @click="chooseLocale('en')"
            >
              <span>English</span>
              <Check
                v-if="locale === 'en'"
                class="h-3.5 w-3.5 text-[var(--accent-primary)]"
                aria-hidden="true"
              />
            </button>
          </div>
        </Transition>
      </div>

      <!-- View Menu -->
      <div class="relative flex h-full items-center">
        <button
          type="button"
          aria-haspopup="menu"
          :aria-expanded="openMenu === 'view'"
          class="inline-flex h-6.5 cursor-pointer items-center rounded-md px-2 text-[12px] font-medium tracking-[-0.005em] transition-colors focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--accent-primary)]"
          :class="
            openMenu === 'view'
              ? 'bg-[var(--text-primary)]/[0.08] text-[var(--text-primary)]'
              : 'text-[var(--text-secondary)] hover:bg-[var(--text-primary)]/[0.05] hover:text-[var(--text-primary)]'
          "
          @click="toggleMenu('view')"
          @mouseenter="handleMenuHover('view')"
        >
          {{ t("menu.view") }}
        </button>

        <Transition name="fsd-menu">
          <div
            v-if="openMenu === 'view'"
            role="menu"
            aria-label="View menu"
            class="absolute top-[calc(100%+2px)] left-0 w-52 origin-top-left rounded-xl border border-[var(--border-default)] bg-[var(--bg-elevated)] p-1 text-[12.5px] text-[var(--text-primary)] shadow-[0_14px_36px_-10px_rgba(9,9,11,0.18),0_2px_8px_-2px_rgba(9,9,11,0.06)] dark:shadow-[0_18px_40px_-10px_rgba(0,0,0,0.62)]"
          >
            <button
              type="button"
              role="menuitemcheckbox"
              :aria-checked="gridVisible"
              class="flex w-full cursor-pointer items-center justify-between gap-2 rounded-lg px-2.5 py-1.5 text-left transition-colors hover:bg-[var(--bg-surface)] focus-visible:bg-[var(--bg-surface)] focus-visible:outline-none"
              @click="trigger('toggle_grid')"
            >
              <span class="inline-flex items-center gap-2">
                <Grid3x3 class="h-3.5 w-3.5 text-[var(--text-secondary)]" aria-hidden="true" />
                <span>{{ t("sidebar.grid") }}</span>
              </span>
              <Check
                v-if="gridVisible"
                class="h-3.5 w-3.5 shrink-0 text-[var(--accent-primary)]"
                aria-hidden="true"
              />
            </button>

            <button
              type="button"
              role="menuitemcheckbox"
              :aria-checked="rulerVisible"
              class="flex w-full cursor-pointer items-center justify-between gap-2 rounded-lg px-2.5 py-1.5 text-left transition-colors hover:bg-[var(--bg-surface)] focus-visible:bg-[var(--bg-surface)] focus-visible:outline-none"
              @click="trigger('toggle_ruler')"
            >
              <span class="inline-flex items-center gap-2">
                <Ruler class="h-3.5 w-3.5 text-[var(--text-secondary)]" aria-hidden="true" />
                <span>{{ t("menu.ruler") }}</span>
              </span>
              <Check
                v-if="rulerVisible"
                class="h-3.5 w-3.5 shrink-0 text-[var(--accent-primary)]"
                aria-hidden="true"
              />
            </button>

            <button
              type="button"
              role="menuitemcheckbox"
              :aria-checked="quickBarVisible"
              class="flex w-full cursor-pointer items-center justify-between gap-2 rounded-lg px-2.5 py-1.5 text-left transition-colors hover:bg-[var(--bg-surface)] focus-visible:bg-[var(--bg-surface)] focus-visible:outline-none"
              @click="trigger('toggle_quickbar')"
            >
              <span class="inline-flex items-center gap-2">
                <LayoutGrid class="h-3.5 w-3.5 text-[var(--text-secondary)]" aria-hidden="true" />
                <span>{{ t("menu.quickbar") }}</span>
              </span>
              <Check
                v-if="quickBarVisible"
                class="h-3.5 w-3.5 shrink-0 text-[var(--accent-primary)]"
                aria-hidden="true"
              />
            </button>

            <button
              type="button"
              role="menuitemcheckbox"
              :aria-checked="minimapVisible"
              class="flex w-full cursor-pointer items-center justify-between gap-2 rounded-lg px-2.5 py-1.5 text-left transition-colors hover:bg-[var(--bg-surface)] focus-visible:bg-[var(--bg-surface)] focus-visible:outline-none"
              @click="trigger('toggle_minimap')"
            >
              <span class="inline-flex items-center gap-2">
                <MapIcon class="h-3.5 w-3.5 text-[var(--text-secondary)]" aria-hidden="true" />
                <span>{{ t("menu.minimap") }}</span>
              </span>
              <Check
                v-if="minimapVisible"
                class="h-3.5 w-3.5 shrink-0 text-[var(--accent-primary)]"
                aria-hidden="true"
              />
            </button>

            <button
              type="button"
              role="menuitemcheckbox"
              :aria-checked="isDark"
              class="flex w-full cursor-pointer items-center justify-between gap-2 rounded-lg px-2.5 py-1.5 text-left transition-colors hover:bg-[var(--bg-surface)] focus-visible:bg-[var(--bg-surface)] focus-visible:outline-none"
              @click="trigger('toggle_theme')"
            >
              <span class="inline-flex items-center gap-2">
                <Moon class="h-3.5 w-3.5 text-[var(--text-secondary)]" aria-hidden="true" />
                <span>{{ t("menu.darkMode") }}</span>
              </span>
              <Check
                v-if="isDark"
                class="h-3.5 w-3.5 shrink-0 text-[var(--accent-primary)]"
                aria-hidden="true"
              />
            </button>
          </div>
        </Transition>
      </div>

      <!-- Preferences Menu -->
      <div class="relative flex h-full items-center">
        <button
          type="button"
          aria-haspopup="menu"
          :aria-expanded="openMenu === 'preferences'"
          class="inline-flex h-6.5 cursor-pointer items-center gap-1.5 rounded-md px-2 text-[12px] font-medium tracking-[-0.005em] transition-colors focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--accent-primary)]"
          :class="
            openMenu === 'preferences'
              ? 'bg-[var(--text-primary)]/[0.08] text-[var(--text-primary)]'
              : 'text-[var(--text-secondary)] hover:bg-[var(--text-primary)]/[0.05] hover:text-[var(--text-primary)]'
          "
          @click="toggleMenu('preferences')"
          @mouseenter="handleMenuHover('preferences')"
        >
          <span>{{ t("menu.preferences") }}</span>
          <span
            v-if="mcpActive"
            class="h-1.5 w-1.5 rounded-full bg-[var(--success)]"
            title="MCP bridge running"
            aria-hidden="true"
          />
        </button>

        <Transition name="fsd-menu">
          <div
            v-if="openMenu === 'preferences'"
            role="menu"
            aria-label="Preferences menu"
            class="absolute top-[calc(100%+2px)] left-0 w-56 origin-top-left rounded-xl border border-[var(--border-default)] bg-[var(--bg-elevated)] p-1 text-[12.5px] text-[var(--text-primary)] shadow-[0_14px_36px_-10px_rgba(9,9,11,0.18),0_2px_8px_-2px_rgba(9,9,11,0.06)] dark:shadow-[0_18px_40px_-10px_rgba(0,0,0,0.62)]"
          >
            <button
              type="button"
              role="menuitem"
              class="flex w-full cursor-pointer items-center justify-between gap-2 rounded-lg px-2.5 py-1.5 text-left transition-colors hover:bg-[var(--bg-surface)] focus-visible:bg-[var(--bg-surface)] focus-visible:outline-none"
              @click="trigger('mcp')"
            >
              <span class="inline-flex min-w-0 items-center gap-2">
                <Plug
                  class="h-3.5 w-3.5 shrink-0 text-[var(--text-secondary)]"
                  aria-hidden="true"
                />
                <span class="truncate">{{ t("menu.mcpServer") }}</span>
              </span>
              <span
                class="inline-flex shrink-0 items-center gap-1 rounded-full px-1.5 py-0.5 text-[10px] font-medium leading-none"
                :class="
                  mcpActive
                    ? 'bg-[var(--success-soft)] text-[var(--success-text)]'
                    : 'bg-[var(--bg-surface)] text-[var(--text-secondary)]'
                "
              >
                <span
                  v-if="mcpActive"
                  class="h-1.5 w-1.5 rounded-full bg-[var(--success)]"
                  aria-hidden="true"
                />
                {{ mcpActive ? "Live" : "stdio" }}
              </span>
            </button>
          </div>
        </Transition>
      </div>

      <!-- Left-side draggable filler -->
      <div
        class="h-full min-w-[12px] flex-1"
        @mousedown="handleDragStart"
        @dblclick="handleToggleMaximize"
      />
    </div>

    <!-- Center: quiet wordmark / drag region -->
    <div
      class="flex h-full min-w-0 items-center justify-center px-3"
      @mousedown="handleDragStart"
      @dblclick="handleToggleMaximize"
    >
      <span
        class="hidden truncate text-[11.5px] font-medium tracking-[-0.01em] text-[var(--text-secondary)]/75 sm:inline"
      >
        FSD
      </span>
    </div>

    <!-- Right: drag filler + language switcher + theme toggle + caption controls -->
    <div class="flex h-full min-w-0 items-center justify-end">
      <div
        class="h-full min-w-[12px] flex-1"
        @mousedown="handleDragStart"
        @dblclick="handleToggleMaximize"
      />

      <!-- Language switcher (Globe) -->
      <div class="relative mr-0.5 flex h-full items-center">
        <button
          type="button"
          :aria-expanded="openMenu === 'language'"
          :aria-label="t('menu.language')"
          :title="`${t('menu.language')}: ${locale === 'vi' ? 'Tiếng Việt' : 'English'}`"
          class="inline-flex h-6.5 w-6.5 shrink-0 cursor-pointer items-center justify-center rounded-md transition-colors"
          :class="
            openMenu === 'language'
              ? 'bg-[var(--text-primary)]/[0.09] text-[var(--text-primary)]'
              : 'text-[var(--text-secondary)] hover:bg-[var(--text-primary)]/[0.06] hover:text-[var(--text-primary)]'
          "
          @click="toggleMenu('language')"
        >
          <Globe class="h-3.5 w-3.5" />
        </button>

        <div
          v-if="openMenu === 'language'"
          role="menu"
          class="absolute top-full right-0 mt-1 w-40 rounded-lg border border-[var(--border-default)] bg-[var(--bg-elevated)] p-1 text-[12.5px] text-[var(--text-primary)] shadow-[0_12px_32px_-8px_rgba(9,9,11,0.16),0_2px_6px_-2px_rgba(9,9,11,0.06)] dark:shadow-[0_16px_36px_-8px_rgba(0,0,0,0.55)]"
        >
          <button
            type="button"
            role="menuitemradio"
            :aria-checked="locale === 'vi'"
            class="flex w-full cursor-pointer items-center justify-between gap-2 rounded-md px-2.5 py-1.5 text-left transition-colors hover:bg-[var(--bg-surface)]"
            :class="locale === 'vi' ? 'font-semibold' : ''"
            @click="chooseLocale('vi')"
          >
            <span>Tiếng Việt</span>
            <Check v-if="locale === 'vi'" class="h-3.5 w-3.5 text-[var(--accent-primary)]" />
          </button>
          <button
            type="button"
            role="menuitemradio"
            :aria-checked="locale === 'en'"
            class="flex w-full cursor-pointer items-center justify-between gap-2 rounded-md px-2.5 py-1.5 text-left transition-colors hover:bg-[var(--bg-surface)]"
            :class="locale === 'en' ? 'font-semibold' : ''"
            @click="chooseLocale('en')"
          >
            <span>English</span>
            <Check v-if="locale === 'en'" class="h-3.5 w-3.5 text-[var(--accent-primary)]" />
          </button>
        </div>
      </div>

      <button
        type="button"
        :aria-label="isDark ? t('menu.switchToLight') : t('menu.switchToDark')"
        :title="isDark ? t('menu.switchToLight') : t('menu.switchToDark')"
        class="mr-2 inline-flex h-6.5 w-6.5 shrink-0 cursor-pointer items-center justify-center rounded-md text-[var(--text-secondary)] transition-colors hover:bg-[var(--text-primary)]/[0.06] hover:text-[var(--text-primary)] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--accent-primary)]"
        @click="toggleTheme"
      >
        <Sun v-if="isDark" class="h-3.5 w-3.5" aria-hidden="true" />
        <Moon v-else class="h-3.5 w-3.5" aria-hidden="true" />
      </button>

      <template v-if="isDesktop">
        <span class="h-3.5 w-px shrink-0 bg-[var(--border-default)]/90" aria-hidden="true" />
        <div class="flex h-full items-stretch">
          <button
            type="button"
            :aria-label="t('menu.minimize')"
            class="inline-flex w-11 cursor-pointer items-center justify-center text-[var(--text-secondary)] transition-colors duration-100 hover:bg-[var(--text-primary)]/[0.06] hover:text-[var(--text-primary)]"
            @click="handleMinimize"
          >
            <Minus class="h-3.5 w-3.5" :stroke-width="1.6" />
          </button>
          <button
            type="button"
            :aria-label="isMaximized ? t('menu.restore') : t('menu.maximize')"
            class="inline-flex w-11 cursor-pointer items-center justify-center text-[var(--text-secondary)] transition-colors duration-100 hover:bg-[var(--text-primary)]/[0.06] hover:text-[var(--text-primary)]"
            @click="handleToggleMaximize"
          >
            <Copy v-if="isMaximized" class="h-[11px] w-[11px] -scale-x-100" :stroke-width="1.6" />
            <Square v-else class="h-[10.5px] w-[10.5px]" :stroke-width="1.6" />
          </button>
          <button
            type="button"
            :aria-label="t('menu.closeApp')"
            class="inline-flex w-11 cursor-pointer items-center justify-center text-[var(--text-secondary)] transition-colors duration-100 hover:bg-[#c42b1c] hover:text-white"
            @click="handleCloseWindow"
          >
            <X class="h-4 w-4" :stroke-width="1.5" />
          </button>
        </div>
      </template>
    </div>
  </nav>
</template>

<style scoped>
.fsd-menu-kbd {
  flex-shrink: 0;
  border-radius: 5px;
  border: 1px solid var(--border-default);
  background: var(--bg-surface);
  padding: 1px 5px;
  font-family: ui-monospace, SFMono-Regular, Menlo, Monaco, Consolas, monospace;
  font-size: 10px;
  line-height: 1.3;
  color: var(--text-secondary);
}

.fsd-menu-enter-active,
.fsd-menu-leave-active {
  transition:
    opacity 120ms ease,
    transform 130ms cubic-bezier(0.22, 1, 0.36, 1);
}

.fsd-menu-enter-from,
.fsd-menu-leave-to {
  opacity: 0;
  transform: translateY(-4px) scale(0.98);
}

@media (prefers-reduced-motion: reduce) {
  .fsd-menu-enter-active,
  .fsd-menu-leave-active {
    transition: none;
  }
}
</style>
