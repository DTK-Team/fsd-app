<script setup lang="ts">
import { nextTick, onBeforeUnmount, onMounted, ref } from "vue";

export interface MenuItem {
  id: string;
  label: string;
  hint?: string;
  disabled?: boolean;
  danger?: boolean;
  separatorBefore?: boolean;
}

const props = defineProps<{ x: number; y: number; items: MenuItem[] }>();
const emit = defineEmits<{ (e: "action", id: string): void; (e: "close"): void }>();

const EDGE_MARGIN = 8;
const menuRef = ref<HTMLUListElement | null>(null);
const position = ref({ x: props.x, y: props.y });

function onKeyDown(e: KeyboardEvent) {
  if (e.isComposing) return;
  if (e.key === "Escape") {
    e.preventDefault();
    e.stopPropagation();
    emit("close");
  }
}
const onScroll = () => emit("close");

onMounted(async () => {
  window.addEventListener("keydown", onKeyDown, true);
  window.addEventListener("wheel", onScroll, { passive: true });
  window.addEventListener("blur", onScroll);
  await nextTick();
  const el = menuRef.value;
  if (!el) return;
  // Không tràn mép cửa sổ.
  position.value = {
    x: Math.max(EDGE_MARGIN, Math.min(props.x, window.innerWidth - el.offsetWidth - EDGE_MARGIN)),
    y: Math.max(EDGE_MARGIN, Math.min(props.y, window.innerHeight - el.offsetHeight - EDGE_MARGIN)),
  };
});
onBeforeUnmount(() => {
  window.removeEventListener("keydown", onKeyDown, true);
  window.removeEventListener("wheel", onScroll);
  window.removeEventListener("blur", onScroll);
});
</script>

<template>
  <div class="ctx-backdrop" @mousedown="emit('close')" @contextmenu.prevent="emit('close')">
    <ul
      ref="menuRef"
      class="ctx-menu"
      :style="{ left: `${position.x}px`, top: `${position.y}px` }"
      role="menu"
      @mousedown.stop
      @contextmenu.prevent.stop
    >
      <template v-for="item in items" :key="item.id">
        <li v-if="item.separatorBefore" class="ctx-sep" role="separator" />
        <li
          class="ctx-item"
          :class="{ disabled: item.disabled, danger: item.danger }"
          role="menuitem"
          :aria-disabled="item.disabled"
          @click="!item.disabled && emit('action', item.id)"
        >
          <span>{{ item.label }}</span>
          <span v-if="item.hint" class="ctx-hint">{{ item.hint }}</span>
        </li>
      </template>
    </ul>
  </div>
</template>

<style scoped>
.ctx-backdrop {
  position: fixed;
  inset: 0;
  z-index: 1000;
}
.ctx-menu {
  position: fixed;
  min-width: 220px;
  margin: 0;
  padding: 4px;
  list-style: none;
  background: var(--bg-elevated);
  border: 1px solid var(--border-default);
  border-radius: 8px;
  box-shadow: 0 10px 28px -6px rgba(9, 9, 11, 0.22);
  font-family: inherit;
  font-size: 13px;
}
.ctx-item {
  display: flex;
  justify-content: space-between;
  gap: 24px;
  padding: 6px 10px;
  border-radius: 4px;
  cursor: pointer;
  color: var(--text-primary);
}
.ctx-item:hover:not(.disabled) {
  background: var(--bg-canvas);
}
.ctx-item.disabled {
  color: var(--text-secondary);
  opacity: 0.5;
  cursor: default;
}
.ctx-item.danger {
  color: var(--danger-text);
}
.ctx-item.danger:hover:not(.disabled) {
  background: var(--danger-soft);
}
.ctx-hint {
  color: var(--text-secondary);
  font-size: 12px;
}
.ctx-sep {
  height: 1px;
  margin: 4px 0;
  background: var(--border-default);
}
</style>
