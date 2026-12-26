<script setup lang="ts">
import { onBeforeUnmount, onMounted, ref } from "vue";
import { ChevronDown, ChevronRight, Keyboard, Minus, Moon, Square, X } from "lucide-vue-next";
import type { FileMenuAction } from "../../adapters/backendAdapter";
import { useTheme } from "../../composables/useTheme";

const { isDark, toggleTheme } = useTheme();

const props = defineProps<{
  hasActiveBoard: boolean;
  isDesktop: boolean;
}>();

const emit = defineEmits<{
  (e: "action", action: FileMenuAction): void;
}>();

type OpenMenu = "file" | "settings" | null;
const openMenu = ref<OpenMenu>(null);
const barRef = ref<HTMLElement | null>(null);

function invokeWindowCommand(command: string): void {
  const invoke = (
    globalThis as {
      __TAURI_INTERNALS__?: { invoke?: (cmd: string) => Promise<unknown> };
    }
  ).__TAURI_INTERNALS__?.invoke;
  if (invoke) {
    void invoke(command).catch(() => undefined);
  }
}

function handleDragStart(e: MouseEvent): void {
  if (!props.isDesktop || e.button !== 0 || e.detail > 1) return;
  openMenu.value = null;
  invokeWindowCommand("window_start_dragging");
}

function handleMinimize(): void {
  invokeWindowCommand("window_minimize");
}

function handleToggleMaximize(): void {
  if (!props.isDesktop) return;
  invokeWindowCommand("window_toggle_maximize");
}

function handleCloseWindow(): void {
  openMenu.value = null;
  if (props.isDesktop) {
    invokeWindowCommand("window_close");
  }
}

function toggleMenu(menu: Exclude<OpenMenu, null>): void {
  openMenu.value = openMenu.value === menu ? null : menu;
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
});

onBeforeUnmount(() => {
  document.removeEventListener("pointerdown", handlePointerDown);
  window.removeEventListener("keydown", handleKeydown, true);
});
</script>

<template>
  <nav
    ref="barRef"
    aria-label="Thanh tiêu đề và menu ứng dụng"
    class="relative z-40 flex h-10 shrink-0 items-center justify-between border-b border-[var(--border-default)] bg-[var(--bg-surface)] pl-3 select-none"
  >
    <!-- Left: Logo + File + Settings -->
    <div class="flex items-center gap-2">
      <img
        :src="isDark ? '/brand/logo-dark.png' : '/brand/logo-light-bg.png'"
        alt="DrawTeam (FSD)"
        class="h-6 w-6 rounded-md border border-[var(--border-default)] object-contain"
      />

      <!-- File Menu -->
      <div class="relative">
        <button
          type="button"
          :aria-expanded="openMenu === 'file'"
          class="inline-flex h-7 cursor-pointer items-center gap-1 rounded-lg px-2.5 text-xs font-medium transition"
          :class="
            openMenu === 'file'
              ? 'bg-[var(--primary)] text-[var(--primary-fg)]'
              : 'border border-[var(--border-default)] bg-[var(--bg-app)] text-[var(--text-primary)] hover:bg-[var(--bg-canvas)]'
          "
          @click="toggleMenu('file')"
        >
          <span>File</span>
          <ChevronDown class="h-3.5 w-3.5 opacity-75" />
        </button>

        <div
          v-if="openMenu === 'file'"
          role="menu"
          class="absolute top-full left-0 mt-1.5 w-60 rounded-xl border border-[var(--border-default)] bg-[var(--bg-elevated)] p-1.5 text-[13px] shadow-[0_14px_34px_-10px_rgba(9,9,11,0.18)]"
        >
          <button
            type="button"
            role="menuitem"
            class="flex w-full cursor-pointer items-center justify-between rounded-lg px-2.5 py-2 text-left transition hover:bg-[var(--bg-surface)]"
            @click="trigger('new')"
          >
            <span>New</span>
            <span class="text-xs text-[var(--text-secondary)]">Ctrl+N</span>
          </button>

          <div class="my-1 border-t border-[var(--border-default)]/70" />

          <button
            type="button"
            role="menuitem"
            class="flex w-full cursor-pointer items-center justify-between rounded-lg px-2.5 py-2 text-left transition hover:bg-[var(--bg-surface)]"
            @click="trigger('open')"
          >
            <span>Open...</span>
            <span class="text-xs text-[var(--text-secondary)]">Ctrl+O</span>
          </button>

          <div class="my-1 border-t border-[var(--border-default)]/70" />

          <button
            type="button"
            role="menuitem"
            :disabled="!hasActiveBoard"
            class="flex w-full cursor-pointer items-center justify-between rounded-lg px-2.5 py-2 text-left transition hover:bg-[var(--bg-surface)] disabled:cursor-not-allowed disabled:opacity-45"
            @click="trigger('save')"
          >
            <span>Save</span>
            <span class="text-xs text-[var(--text-secondary)]">Ctrl+S</span>
          </button>
          <button
            type="button"
            role="menuitem"
            :disabled="!hasActiveBoard"
            class="flex w-full cursor-pointer items-center justify-between rounded-lg px-2.5 py-2 text-left transition hover:bg-[var(--bg-surface)] disabled:cursor-not-allowed disabled:opacity-45"
            @click="trigger('save_as')"
          >
            <span>Save As...</span>
            <span class="text-xs text-[var(--text-secondary)]">Ctrl+Shift+S</span>
          </button>
          <button
            type="button"
            role="menuitem"
            :disabled="!hasActiveBoard"
            class="flex w-full cursor-pointer items-center justify-between rounded-lg px-2.5 py-2 text-left font-medium text-[var(--accent-primary)] transition hover:bg-[var(--accent-soft)] disabled:cursor-not-allowed disabled:opacity-45"
            @click="trigger('export')"
          >
            <span>Export...</span>
            <span class="text-xs font-normal text-[var(--text-secondary)]">Ctrl+E</span>
          </button>

          <div class="my-1 border-t border-[var(--border-default)]/70" />

          <button
            type="button"
            role="menuitem"
            :disabled="!hasActiveBoard"
            class="flex w-full cursor-pointer items-center justify-between rounded-lg px-2.5 py-2 text-left transition hover:bg-[var(--bg-surface)] disabled:cursor-not-allowed disabled:opacity-45"
            @click="trigger('close')"
          >
            <span>Close Board</span>
            <span class="text-xs text-[var(--text-secondary)]">Ctrl+W</span>
          </button>
          <button
            type="button"
            role="menuitem"
            class="flex w-full cursor-pointer items-center justify-between rounded-lg px-2.5 py-2 text-left transition hover:bg-[var(--bg-surface)]"
            @click="handleCloseWindow"
          >
            <span>Close Window</span>
            <span class="text-xs text-[var(--text-secondary)]">Alt+F4</span>
          </button>
        </div>
      </div>

      <!-- Settings Menu -->
      <div class="relative">
        <button
          type="button"
          :aria-expanded="openMenu === 'settings'"
          class="inline-flex h-7 cursor-pointer items-center gap-1 rounded-lg px-2.5 text-xs font-medium transition"
          :class="
            openMenu === 'settings'
              ? 'bg-[var(--primary)] text-[var(--primary-fg)]'
              : 'border border-[var(--border-default)] bg-[var(--bg-app)] text-[var(--text-secondary)] hover:bg-[var(--bg-canvas)] hover:text-[var(--text-primary)]'
          "
          @click="toggleMenu('settings')"
        >
          <span>Settings</span>
          <ChevronDown class="h-3.5 w-3.5 opacity-75" />
        </button>

        <div
          v-if="openMenu === 'settings'"
          role="menu"
          class="absolute top-full left-0 mt-1.5 w-60 rounded-xl border border-[var(--border-default)] bg-[var(--bg-elevated)] p-1.5 text-[13px] shadow-[0_14px_34px_-10px_rgba(9,9,11,0.18)]"
        >
          <button
            type="button"
            role="menuitemcheckbox"
            :aria-checked="isDark"
            class="flex w-full cursor-pointer items-center justify-between gap-2 rounded-lg px-2.5 py-2 text-left font-medium transition hover:bg-[var(--bg-surface)]"
            @click="toggleTheme"
          >
            <span class="inline-flex items-center gap-2">
              <Moon class="h-4 w-4 text-[var(--text-secondary)]" />
              <span>Giao diện tối</span>
            </span>
            <span
              class="relative inline-flex h-5 w-9 shrink-0 items-center rounded-full transition-colors"
              :class="isDark ? 'bg-[var(--accent-primary)]' : 'bg-[var(--border-strong)]'"
              aria-hidden="true"
            >
              <span
                class="inline-block h-3.5 w-3.5 transform rounded-full bg-white shadow-xs transition-transform"
                :class="isDark ? 'translate-x-4.5' : 'translate-x-1'"
              />
            </span>
          </button>

          <div class="my-1 border-t border-[var(--border-default)]/70" />

          <button
            type="button"
            role="menuitem"
            class="flex w-full cursor-pointer items-center justify-between gap-2 rounded-lg px-2.5 py-2 text-left font-medium transition hover:bg-[var(--bg-surface)]"
            @click="trigger('shortcuts')"
          >
            <span class="inline-flex items-center gap-2">
              <Keyboard class="h-4 w-4 text-[var(--text-secondary)]" />
              <span>Phím tắt</span>
            </span>
            <span
              class="inline-flex items-center gap-1 text-xs font-normal text-[var(--text-secondary)]"
            >
              Ctrl+/
              <ChevronRight class="h-3.5 w-3.5" />
            </span>
          </button>
        </div>
      </div>
    </div>

    <!-- Center drag region for moving/maximizing Tauri window -->
    <div
      class="h-full min-w-[24px] flex-1"
      @mousedown="handleDragStart"
      @dblclick="handleToggleMaximize"
    />

    <!-- Right: Window controls (only on Tauri desktop) -->
    <div v-if="isDesktop" class="flex h-full items-stretch">
      <button
        type="button"
        aria-label="Thu nhỏ cửa sổ"
        class="inline-flex w-11 cursor-pointer items-center justify-center text-[var(--text-secondary)] transition hover:bg-[var(--bg-canvas)] hover:text-[var(--text-primary)]"
        @click="handleMinimize"
      >
        <Minus class="h-3.5 w-3.5" />
      </button>
      <button
        type="button"
        aria-label="Phóng to hoặc khôi phục cửa sổ"
        class="inline-flex w-11 cursor-pointer items-center justify-center text-[var(--text-secondary)] transition hover:bg-[var(--bg-canvas)] hover:text-[var(--text-primary)]"
        @click="handleToggleMaximize"
      >
        <Square class="h-3 w-3" />
      </button>
      <button
        type="button"
        aria-label="Đóng ứng dụng"
        class="inline-flex w-11 cursor-pointer items-center justify-center text-[var(--text-secondary)] transition hover:bg-[#e81123] hover:text-white"
        @click="handleCloseWindow"
      >
        <X class="h-4 w-4" />
      </button>
    </div>
  </nav>
</template>
