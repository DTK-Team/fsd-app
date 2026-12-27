<script setup lang="ts">
import { onBeforeUnmount, onMounted, ref } from "vue";
import {
  Check,
  Copy,
  Download,
  FilePlus2,
  FolderOpen,
  Globe,
  Keyboard,
  LogOut,
  Minus,
  Moon,
  Save,
  SaveAll,
  Square,
  Sun,
  X,
} from "lucide-vue-next";
import type { FileMenuAction } from "../../adapters/backendAdapter";
import { useTheme } from "../../composables/useTheme";
import { useLocale, type Locale } from "../../composables/useLocale";

const { isDark, toggleTheme } = useTheme();
const { locale, setLocale, t } = useLocale();

const props = defineProps<{
  hasActiveBoard: boolean;
  isDesktop: boolean;
  boardTitle?: string;
}>();

const emit = defineEmits<{
  (e: "action", action: FileMenuAction): void;
}>();

type OpenMenu = "file" | "settings" | "language" | null;
const openMenu = ref<OpenMenu>(null);
const isMaximized = ref(false);
const barRef = ref<HTMLElement | null>(null);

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

function handleMenuHover(menu: "file" | "settings"): void {
  if (openMenu.value && openMenu.value !== menu) {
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
    class="relative z-40 grid h-9 shrink-0 grid-cols-[1fr_auto_1fr] items-center border-b border-[var(--border-default)] bg-[var(--bg-surface)] select-none"
  >
    <!-- Left: Logo + flat SaaS menu items -->
    <div class="flex h-full min-w-0 items-center gap-0.5 pl-2.5">
      <div
        class="mr-1.5 flex items-center"
        @mousedown="handleDragStart"
        @dblclick="handleToggleMaximize"
      >
        <img
          :src="isDark ? '/brand/logo-dark.png' : '/brand/logo-light-bg.png'"
          alt="FSD"
          class="h-5 w-5 shrink-0 rounded-[5px] object-contain ring-1 ring-[var(--border-default)]/80"
        />
      </div>

      <span class="mr-1 h-3.5 w-px shrink-0 bg-[var(--border-default)]" aria-hidden="true" />

      <!-- File Menu -->
      <div class="relative flex h-full items-center">
        <button
          type="button"
          :aria-expanded="openMenu === 'file'"
          class="inline-flex h-6.5 cursor-pointer items-center rounded-md px-2 text-[12px] font-medium transition-colors"
          :class="
            openMenu === 'file'
              ? 'bg-[var(--text-primary)]/[0.09] text-[var(--text-primary)]'
              : 'text-[var(--text-secondary)] hover:bg-[var(--text-primary)]/[0.06] hover:text-[var(--text-primary)]'
          "
          @click="toggleMenu('file')"
          @mouseenter="handleMenuHover('file')"
        >
          {{ t("menu.file") }}
        </button>

        <div
          v-if="openMenu === 'file'"
          role="menu"
          class="absolute top-full left-0 mt-1 w-60 rounded-lg border border-[var(--border-default)] bg-[var(--bg-elevated)] p-1 text-[12.5px] text-[var(--text-primary)] shadow-[0_12px_32px_-8px_rgba(9,9,11,0.16),0_2px_6px_-2px_rgba(9,9,11,0.06)] dark:shadow-[0_16px_36px_-8px_rgba(0,0,0,0.55)]"
        >
          <button
            type="button"
            role="menuitem"
            class="flex w-full cursor-pointer items-center justify-between gap-2 rounded-md px-2 py-1.5 text-left transition-colors hover:bg-[var(--bg-surface)]"
            @click="trigger('new')"
          >
            <span class="inline-flex items-center gap-2">
              <FilePlus2 class="h-3.5 w-3.5 text-[var(--text-secondary)]" />
              <span>{{ t("menu.new") }}</span>
            </span>
            <span class="font-mono text-[10.5px] text-[var(--text-secondary)]/80">Ctrl+N</span>
          </button>

          <button
            type="button"
            role="menuitem"
            class="flex w-full cursor-pointer items-center justify-between gap-2 rounded-md px-2 py-1.5 text-left transition-colors hover:bg-[var(--bg-surface)]"
            @click="trigger('open')"
          >
            <span class="inline-flex items-center gap-2">
              <FolderOpen class="h-3.5 w-3.5 text-[var(--text-secondary)]" />
              <span>{{ t("menu.open") }}</span>
            </span>
            <span class="font-mono text-[10.5px] text-[var(--text-secondary)]/80">Ctrl+O</span>
          </button>

          <div class="my-1 border-t border-[var(--border-default)]/70" />

          <button
            type="button"
            role="menuitem"
            :disabled="!hasActiveBoard"
            class="flex w-full cursor-pointer items-center justify-between gap-2 rounded-md px-2 py-1.5 text-left transition-colors hover:bg-[var(--bg-surface)] disabled:cursor-not-allowed disabled:opacity-40 disabled:hover:bg-transparent"
            @click="trigger('save')"
          >
            <span class="inline-flex items-center gap-2">
              <Save class="h-3.5 w-3.5 text-[var(--text-secondary)]" />
              <span>{{ t("menu.save") }}</span>
            </span>
            <span class="font-mono text-[10.5px] text-[var(--text-secondary)]/80">Ctrl+S</span>
          </button>
          <button
            type="button"
            role="menuitem"
            :disabled="!hasActiveBoard"
            class="flex w-full cursor-pointer items-center justify-between gap-2 rounded-md px-2 py-1.5 text-left transition-colors hover:bg-[var(--bg-surface)] disabled:cursor-not-allowed disabled:opacity-40 disabled:hover:bg-transparent"
            @click="trigger('save_as')"
          >
            <span class="inline-flex items-center gap-2">
              <SaveAll class="h-3.5 w-3.5 text-[var(--text-secondary)]" />
              <span>{{ t("menu.saveAs") }}</span>
            </span>
            <span class="font-mono text-[10.5px] text-[var(--text-secondary)]/80">
              Ctrl+Shift+S
            </span>
          </button>
          <button
            type="button"
            role="menuitem"
            :disabled="!hasActiveBoard"
            class="flex w-full cursor-pointer items-center justify-between gap-2 rounded-md px-2 py-1.5 text-left font-medium text-[var(--accent-primary)] transition-colors hover:bg-[var(--accent-soft)] disabled:cursor-not-allowed disabled:opacity-40 disabled:hover:bg-transparent"
            @click="trigger('export')"
          >
            <span class="inline-flex items-center gap-2">
              <Download class="h-3.5 w-3.5" />
              <span>{{ t("menu.export") }}</span>
            </span>
            <span class="font-mono text-[10.5px] font-normal text-[var(--text-secondary)]/80">
              Ctrl+E
            </span>
          </button>

          <div class="my-1 border-t border-[var(--border-default)]/70" />

          <button
            type="button"
            role="menuitem"
            :disabled="!hasActiveBoard"
            class="flex w-full cursor-pointer items-center justify-between gap-2 rounded-md px-2 py-1.5 text-left transition-colors hover:bg-[var(--bg-surface)] disabled:cursor-not-allowed disabled:opacity-40 disabled:hover:bg-transparent"
            @click="trigger('close')"
          >
            <span class="inline-flex items-center gap-2">
              <X class="h-3.5 w-3.5 text-[var(--text-secondary)]" />
              <span>{{ t("menu.closeBoard") }}</span>
            </span>
            <span class="font-mono text-[10.5px] text-[var(--text-secondary)]/80">Ctrl+W</span>
          </button>
          <button
            v-if="isDesktop"
            type="button"
            role="menuitem"
            class="flex w-full cursor-pointer items-center justify-between gap-2 rounded-md px-2 py-1.5 text-left transition-colors hover:bg-[var(--danger-soft)] hover:text-[var(--danger)]"
            @click="handleCloseWindow"
          >
            <span class="inline-flex items-center gap-2">
              <LogOut class="h-3.5 w-3.5 opacity-80" />
              <span>{{ t("menu.closeWindow") }}</span>
            </span>
            <span class="font-mono text-[10.5px] text-[var(--text-secondary)]/80">Alt+F4</span>
          </button>
        </div>
      </div>

      <!-- Settings Menu -->
      <div class="relative flex h-full items-center">
        <button
          type="button"
          :aria-expanded="openMenu === 'settings'"
          class="inline-flex h-6.5 cursor-pointer items-center rounded-md px-2 text-[12px] font-medium transition-colors"
          :class="
            openMenu === 'settings'
              ? 'bg-[var(--text-primary)]/[0.09] text-[var(--text-primary)]'
              : 'text-[var(--text-secondary)] hover:bg-[var(--text-primary)]/[0.06] hover:text-[var(--text-primary)]'
          "
          @click="toggleMenu('settings')"
          @mouseenter="handleMenuHover('settings')"
        >
          {{ t("menu.settings") }}
        </button>

        <div
          v-if="openMenu === 'settings'"
          role="menu"
          class="absolute top-full left-0 mt-1 w-60 rounded-lg border border-[var(--border-default)] bg-[var(--bg-elevated)] p-1 text-[12.5px] text-[var(--text-primary)] shadow-[0_12px_32px_-8px_rgba(9,9,11,0.16),0_2px_6px_-2px_rgba(9,9,11,0.06)] dark:shadow-[0_16px_36px_-8px_rgba(0,0,0,0.55)]"
        >
          <button
            type="button"
            role="menuitem"
            class="flex w-full cursor-pointer items-center justify-between gap-2 rounded-md px-2 py-1.5 text-left transition-colors hover:bg-[var(--bg-surface)]"
            @click="trigger('shortcuts')"
          >
            <span class="inline-flex items-center gap-2">
              <Keyboard class="h-3.5 w-3.5 text-[var(--text-secondary)]" />
              <span>{{ t("menu.shortcuts") }}</span>
            </span>
            <span class="font-mono text-[10.5px] text-[var(--text-secondary)]/80">Ctrl+/</span>
          </button>
        </div>
      </div>

      <!-- Left-side draggable filler -->
      <div
        class="h-full min-w-[16px] flex-1"
        @mousedown="handleDragStart"
        @dblclick="handleToggleMaximize"
      />
    </div>

    <!-- Center: empty drag handle (board title lives in AppTopbar) -->
    <div
      class="h-full min-w-0 px-3"
      @mousedown="handleDragStart"
      @dblclick="handleToggleMaximize"
    />

    <!-- Right: drag filler + language switcher + quick theme toggle + Windows 11 caption controls -->
    <div class="flex h-full min-w-0 items-center justify-end">
      <div
        class="h-full min-w-[16px] flex-1"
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
        class="mr-1.5 inline-flex h-6.5 w-6.5 shrink-0 cursor-pointer items-center justify-center rounded-md text-[var(--text-secondary)] transition-colors hover:bg-[var(--text-primary)]/[0.06] hover:text-[var(--text-primary)]"
        @click="toggleTheme"
      >
        <Sun v-if="isDark" class="h-3.5 w-3.5" />
        <Moon v-else class="h-3.5 w-3.5" />
      </button>

      <template v-if="isDesktop">
        <span class="h-3.5 w-px shrink-0 bg-[var(--border-default)]" aria-hidden="true" />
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
