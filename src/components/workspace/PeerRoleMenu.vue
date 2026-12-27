<script setup lang="ts">
import { onBeforeUnmount, onMounted, ref } from "vue";
import { Check, ChevronDown, UserMinus } from "lucide-vue-next";
import type { BoardAccessRole } from "@drawteam/contract";

const props = defineProps<{
  role: BoardAccessRole;
  peerLabel: string;
  disabled?: boolean;
}>();

const emit = defineEmits<{
  (e: "change-role", role: BoardAccessRole): void;
  (e: "kick"): void;
}>();

const open = ref(false);
const triggerRef = ref<HTMLButtonElement | null>(null);
const menuRef = ref<HTMLElement | null>(null);
const menuStyle = ref<{ top: string; left: string }>({ top: "0px", left: "0px" });

const MENU_WIDTH = 196;
const MENU_HEIGHT = 138;

function updatePosition() {
  const el = triggerRef.value;
  if (!el) return;
  const rect = el.getBoundingClientRect();
  const left = Math.max(8, Math.min(rect.right - MENU_WIDTH, window.innerWidth - MENU_WIDTH - 8));
  const spaceBelow = window.innerHeight - rect.bottom - 8;
  const top =
    spaceBelow < MENU_HEIGHT && rect.top > MENU_HEIGHT
      ? Math.max(8, rect.top - MENU_HEIGHT - 6)
      : Math.max(8, Math.min(rect.bottom + 6, window.innerHeight - MENU_HEIGHT - 8));
  menuStyle.value = {
    top: `${top}px`,
    left: `${left}px`,
  };
}

function toggle() {
  if (props.disabled) return;
  if (!open.value) updatePosition();
  open.value = !open.value;
}

function selectRole(next: BoardAccessRole) {
  open.value = false;
  if (next === props.role) return;
  emit("change-role", next);
}

function handleKick() {
  open.value = false;
  emit("kick");
}

function handlePointerDown(e: MouseEvent) {
  if (!open.value) return;
  const target = e.target as Node;
  if (triggerRef.value?.contains(target) || menuRef.value?.contains(target)) return;
  open.value = false;
}

function handleKeydown(e: KeyboardEvent) {
  if (open.value && e.key === "Escape") {
    e.preventDefault();
    e.stopPropagation();
    open.value = false;
  }
}

function handleViewportChange(e: Event) {
  if (!open.value) return;
  if (e.type === "scroll" && menuRef.value?.contains(e.target as Node)) return;
  open.value = false;
}

onMounted(() => {
  document.addEventListener("pointerdown", handlePointerDown);
  window.addEventListener("keydown", handleKeydown, true);
  window.addEventListener("scroll", handleViewportChange, true);
  window.addEventListener("resize", handleViewportChange);
});

onBeforeUnmount(() => {
  document.removeEventListener("pointerdown", handlePointerDown);
  window.removeEventListener("keydown", handleKeydown, true);
  window.removeEventListener("scroll", handleViewportChange, true);
  window.removeEventListener("resize", handleViewportChange);
});
</script>

<template>
  <button
    ref="triggerRef"
    type="button"
    :disabled="disabled"
    :aria-expanded="open"
    :aria-label="`Quyền của ${peerLabel}`"
    class="inline-flex h-8 min-w-[78px] cursor-pointer items-center justify-between gap-2 rounded-lg border px-3 text-xs font-semibold transition disabled:cursor-not-allowed disabled:opacity-55"
    :class="
      role === 'kicked'
        ? 'border-[var(--danger)]/40 bg-[var(--danger-soft)] text-[var(--danger-text)] hover:border-[var(--danger)]/70'
        : role === 'can_edit'
          ? 'border-[var(--accent-primary)]/40 bg-[var(--accent-soft)] text-[var(--accent-primary)] hover:border-[var(--accent-primary)]/70'
          : open
            ? 'border-[var(--accent-primary)] bg-[var(--bg-app)] text-[var(--text-primary)] ring-2 ring-[var(--accent-primary)]/15'
            : 'border-[var(--border-default)] bg-[var(--bg-app)] text-[var(--text-primary)] hover:border-[var(--border-strong)]'
    "
    @click="toggle"
  >
    <span>{{ role === "kicked" ? "Đã bị đuổi" : role === "can_edit" ? "Edit" : "View" }}</span>
    <ChevronDown class="h-3.5 w-3.5 shrink-0" aria-hidden="true" />
  </button>

  <Teleport to="body">
    <div
      v-if="open"
      ref="menuRef"
      role="menu"
      :style="{ top: menuStyle.top, left: menuStyle.left, width: `${MENU_WIDTH}px` }"
      class="fixed z-[60] rounded-xl border border-[var(--border-default)] bg-[var(--bg-elevated)] p-1.5 shadow-[0_14px_32px_-8px_rgba(9,9,11,0.18)]"
    >
      <button
        type="button"
        role="menuitemradio"
        :aria-checked="role === 'can_view'"
        class="flex w-full cursor-pointer items-center gap-2 rounded-lg px-2.5 py-2 text-left text-xs transition"
        :class="
          role === 'can_view'
            ? 'bg-[var(--bg-surface)] font-semibold text-[var(--text-primary)]'
            : 'font-medium text-[var(--text-primary)] hover:bg-[var(--bg-surface)]/70'
        "
        @click="selectRole('can_view')"
      >
        <Check
          class="h-3.5 w-3.5 shrink-0"
          :class="role === 'can_view' ? 'opacity-100' : 'opacity-0'"
          aria-hidden="true"
        />
        <span>Chỉ xem (View)</span>
      </button>

      <button
        type="button"
        role="menuitemradio"
        :aria-checked="role === 'can_edit'"
        class="mt-0.5 flex w-full cursor-pointer items-center gap-2 rounded-lg px-2.5 py-2 text-left text-xs text-[var(--accent-primary)] transition"
        :class="
          role === 'can_edit'
            ? 'bg-[var(--accent-soft)] font-semibold'
            : 'font-medium hover:bg-[var(--accent-soft)]/70'
        "
        @click="selectRole('can_edit')"
      >
        <Check
          class="h-3.5 w-3.5 shrink-0"
          :class="role === 'can_edit' ? 'opacity-100' : 'opacity-0'"
          aria-hidden="true"
        />
        <span>Cấp quyền sửa (Edit)</span>
      </button>

      <template v-if="role !== 'kicked'">
        <div class="my-1 border-t border-[var(--border-default)]" />
        <button
          type="button"
          role="menuitem"
          class="flex w-full cursor-pointer items-center gap-2 rounded-lg px-2.5 py-2 text-left text-xs font-medium text-[var(--danger-text)] transition hover:bg-[var(--danger-soft)]"
          @click="handleKick"
        >
          <UserMinus class="h-3.5 w-3.5 shrink-0" aria-hidden="true" />
          <span>Đuổi khỏi phòng</span>
        </button>
      </template>
    </div>
  </Teleport>
</template>
