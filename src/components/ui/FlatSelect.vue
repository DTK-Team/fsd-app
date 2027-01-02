<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, ref, watch } from "vue";
import { Check, ChevronDown } from "lucide-vue-next";

export interface FlatSelectOption {
  value: string;
  label: string;
}

type FlatSelectSize = "xs" | "sm" | "md";

const VIEWPORT_MARGIN = 8;
const MENU_OFFSET = 4;
const ESTIMATED_OPTION_HEIGHT = 32;
const MENU_VERTICAL_PADDING = 8;
const MAX_MENU_HEIGHT = 240;

const props = withDefaults(
  defineProps<{
    modelValue: string;
    options: readonly FlatSelectOption[];
    disabled?: boolean;
    size?: FlatSelectSize;
    ariaLabel?: string;
    id?: string;
    placeholder?: string;
  }>(),
  {
    disabled: false,
    size: "sm",
    ariaLabel: undefined,
    id: undefined,
    placeholder: "Chọn...",
  }
);

const emit = defineEmits<{
  (e: "update:modelValue", value: string): void;
  (e: "change", value: string): void;
}>();

const triggerRef = ref<HTMLButtonElement | null>(null);
const menuRef = ref<HTMLUListElement | null>(null);
const isOpen = ref(false);
const highlightedIndex = ref(-1);
const menuStyle = ref<Record<string, string>>({});

const listboxId = `flat-select-${Math.random().toString(36).slice(2, 9)}`;

const selectedOption = computed(
  () => props.options.find((opt) => opt.value === props.modelValue) ?? null
);

const sizeClass = computed(() => {
  switch (props.size) {
    case "xs":
      return "flat-select-trigger--xs";
    case "md":
      return "flat-select-trigger--md";
    default:
      return "flat-select-trigger--sm";
  }
});

function updateMenuPosition(): void {
  const trigger = triggerRef.value;
  if (!trigger) return;
  const rect = trigger.getBoundingClientRect();
  const estimatedHeight = Math.min(
    MAX_MENU_HEIGHT,
    props.options.length * ESTIMATED_OPTION_HEIGHT + MENU_VERTICAL_PADDING
  );
  const measuredHeight = menuRef.value?.offsetHeight || estimatedHeight;
  const spaceBelow = window.innerHeight - rect.bottom - VIEWPORT_MARGIN;
  const spaceAbove = rect.top - VIEWPORT_MARGIN;
  const openUpward = spaceBelow < measuredHeight && spaceAbove > spaceBelow;

  const minWidth = Math.max(rect.width, 110);
  // Nhãn dài làm menu rộng hơn ô bấm: canh theo bề rộng thật để không tràn mép phải.
  const width = Math.max(minWidth, menuRef.value?.offsetWidth ?? 0);
  const maxLeft = Math.max(VIEWPORT_MARGIN, window.innerWidth - width - VIEWPORT_MARGIN);
  const left = Math.min(Math.max(VIEWPORT_MARGIN, rect.left), maxLeft);

  if (openUpward) {
    const bottom = window.innerHeight - rect.top + MENU_OFFSET;
    menuStyle.value = {
      left: `${left}px`,
      bottom: `${bottom}px`,
      minWidth: `${minWidth}px`,
      maxHeight: `${Math.min(MAX_MENU_HEIGHT, Math.max(120, spaceAbove - MENU_OFFSET))}px`,
    };
  } else {
    const top = rect.bottom + MENU_OFFSET;
    menuStyle.value = {
      left: `${left}px`,
      top: `${top}px`,
      minWidth: `${minWidth}px`,
      maxHeight: `${Math.min(MAX_MENU_HEIGHT, Math.max(120, spaceBelow - MENU_OFFSET))}px`,
    };
  }
}

function openMenu(): void {
  if (props.disabled || props.options.length === 0) return;
  isOpen.value = true;
  const currentIdx = props.options.findIndex((opt) => opt.value === props.modelValue);
  highlightedIndex.value = currentIdx >= 0 ? currentIdx : 0;
  updateMenuPosition();
  void nextTick(() => {
    updateMenuPosition();
    scrollHighlightedIntoView();
  });
}

function closeMenu(returnFocus = false): void {
  if (!isOpen.value) return;
  isOpen.value = false;
  highlightedIndex.value = -1;
  if (returnFocus) {
    triggerRef.value?.focus();
  }
}

function toggleMenu(): void {
  if (isOpen.value) {
    closeMenu(false);
  } else {
    openMenu();
  }
}

function selectOption(value: string): void {
  const changed = value !== props.modelValue;
  closeMenu(true);
  if (changed) {
    emit("update:modelValue", value);
    emit("change", value);
  }
}

function scrollHighlightedIntoView(): void {
  const list = menuRef.value;
  if (!list || highlightedIndex.value < 0) return;
  const target = list.querySelectorAll<HTMLLIElement>('[role="option"]')[highlightedIndex.value];
  target?.scrollIntoView({ block: "nearest" });
}

function moveHighlight(delta: number): void {
  const count = props.options.length;
  if (count === 0) return;
  const next = highlightedIndex.value < 0 ? 0 : (highlightedIndex.value + delta + count) % count;
  highlightedIndex.value = next;
  scrollHighlightedIntoView();
}

function handleTriggerKeydown(event: KeyboardEvent): void {
  if (props.disabled) return;
  switch (event.key) {
    case "ArrowDown":
      event.preventDefault();
      if (!isOpen.value) openMenu();
      else moveHighlight(1);
      break;
    case "ArrowUp":
      event.preventDefault();
      if (!isOpen.value) openMenu();
      else moveHighlight(-1);
      break;
    case "Home":
      if (isOpen.value) {
        event.preventDefault();
        highlightedIndex.value = 0;
        scrollHighlightedIntoView();
      }
      break;
    case "End":
      if (isOpen.value) {
        event.preventDefault();
        highlightedIndex.value = props.options.length - 1;
        scrollHighlightedIntoView();
      }
      break;
    case "Enter":
    case " ":
      event.preventDefault();
      if (!isOpen.value) {
        openMenu();
      } else if (highlightedIndex.value >= 0 && props.options[highlightedIndex.value]) {
        selectOption(props.options[highlightedIndex.value].value);
      }
      break;
    case "Escape":
      if (isOpen.value) {
        event.preventDefault();
        event.stopPropagation();
        closeMenu(true);
      }
      break;
    case "Tab":
      if (isOpen.value) closeMenu(false);
      break;
  }
}

function handleDocumentPointerDown(event: PointerEvent): void {
  if (!isOpen.value) return;
  const target = event.target as Node | null;
  if (!target) return;
  if (triggerRef.value?.contains(target) || menuRef.value?.contains(target)) return;
  closeMenu(false);
}

function handleViewportChange(event: Event): void {
  if (!isOpen.value) return;
  if (event.type === "scroll" && menuRef.value?.contains(event.target as Node | null)) return;
  updateMenuPosition();
}

watch(isOpen, (open) => {
  if (open) {
    document.addEventListener("pointerdown", handleDocumentPointerDown, true);
    window.addEventListener("resize", handleViewportChange);
    window.addEventListener("scroll", handleViewportChange, true);
  } else {
    document.removeEventListener("pointerdown", handleDocumentPointerDown, true);
    window.removeEventListener("resize", handleViewportChange);
    window.removeEventListener("scroll", handleViewportChange, true);
  }
});

watch(
  () => props.disabled,
  (disabled) => {
    if (disabled) closeMenu(false);
  }
);

onBeforeUnmount(() => {
  document.removeEventListener("pointerdown", handleDocumentPointerDown, true);
  window.removeEventListener("resize", handleViewportChange);
  window.removeEventListener("scroll", handleViewportChange, true);
});
</script>

<template>
  <button
    :id="id"
    ref="triggerRef"
    type="button"
    role="combobox"
    class="flat-select-trigger"
    :class="[sizeClass, { 'is-open': isOpen }]"
    :disabled="disabled"
    :aria-label="ariaLabel"
    :aria-expanded="isOpen"
    :aria-controls="isOpen ? listboxId : undefined"
    aria-haspopup="listbox"
    @click="toggleMenu"
    @keydown="handleTriggerKeydown"
  >
    <span class="flat-select-value" :class="{ 'is-placeholder': !selectedOption }">
      <slot name="value" :option="selectedOption">
        {{ selectedOption ? selectedOption.label : placeholder }}
      </slot>
    </span>
    <ChevronDown class="flat-select-chevron" :class="{ 'is-open': isOpen }" aria-hidden="true" />
  </button>

  <Teleport to="body">
    <ul
      v-if="isOpen"
      :id="listboxId"
      ref="menuRef"
      role="listbox"
      class="flat-select-menu"
      :style="menuStyle"
      :aria-label="ariaLabel"
    >
      <li
        v-for="(option, index) in options"
        :key="option.value"
        role="option"
        class="flat-select-option"
        :class="{
          'is-selected': option.value === modelValue,
          'is-highlighted': index === highlightedIndex,
        }"
        :aria-selected="option.value === modelValue"
        @mouseenter="highlightedIndex = index"
        @mousedown.prevent="selectOption(option.value)"
      >
        <slot name="option" :option="option">
          <span class="flat-select-option-label">{{ option.label }}</span>
        </slot>
        <Check v-if="option.value === modelValue" class="flat-select-check" aria-hidden="true" />
      </li>
    </ul>
  </Teleport>
</template>

<style scoped>
.flat-select-trigger {
  width: 100%;
  min-width: 0;
  border: 1px solid var(--border-default);
  background: var(--bg-app);
  color: var(--text-primary);
  font-weight: 500;
  display: inline-flex;
  align-items: center;
  justify-content: space-between;
  gap: 6px;
  cursor: pointer;
  outline: none;
  text-align: left;
  backdrop-filter: none;
  -webkit-backdrop-filter: none;
  transition:
    background-color 120ms ease,
    border-color 120ms ease;
}

.flat-select-trigger--xs {
  height: 28px;
  padding: 0 8px;
  border-radius: 6px;
  font-size: 12px;
  background: var(--bg-surface);
}

.flat-select-trigger--sm {
  height: 32px;
  padding: 0 10px;
  border-radius: 8px;
  font-size: 12.5px;
  border-color: var(--border-strong);
}

.flat-select-trigger--md {
  height: 36px;
  padding: 0 11px;
  border-radius: 8px;
  font-size: 13px;
}

.flat-select-trigger:hover:not(:disabled) {
  background: var(--bg-surface);
}

.flat-select-trigger.is-open {
  background: var(--bg-app);
}

.flat-select-trigger:focus-visible {
  border-color: var(--border-strong);
  background: var(--bg-app);
}

.flat-select-trigger:disabled {
  cursor: not-allowed;
  opacity: 0.6;
}

.flat-select-value {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.flat-select-value.is-placeholder {
  color: var(--text-secondary);
}

.flat-select-chevron {
  width: 14px;
  height: 14px;
  color: var(--text-secondary);
  flex-shrink: 0;
  transition: transform 140ms ease;
}

.flat-select-chevron.is-open {
  transform: rotate(180deg);
}
</style>

<style>
/* Menu teleport ra body nên dùng style không scoped, giữ nền đặc tuyệt đối (không blur/liquid glass). */
.flat-select-menu {
  position: fixed;
  z-index: 1200;
  margin: 0;
  padding: 4px;
  list-style: none;
  overflow-y: auto;
  background: var(--bg-elevated);
  border: 1px solid var(--border-default);
  border-radius: 8px;
  box-shadow:
    0 10px 25px -5px rgba(9, 9, 11, 0.14),
    0 4px 10px -4px rgba(9, 9, 11, 0.08);
  color: var(--text-primary);
  backdrop-filter: none;
  -webkit-backdrop-filter: none;
}

.flat-select-option {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
  padding: 6px 8px;
  border-radius: 6px;
  font-size: 12.5px;
  line-height: 1.35;
  color: var(--text-primary);
  cursor: pointer;
  user-select: none;
  white-space: nowrap;
}

.flat-select-option.is-highlighted {
  background: var(--bg-canvas);
}

.flat-select-option.is-selected {
  font-weight: 600;
}

.flat-select-option-label {
  overflow: hidden;
  text-overflow: ellipsis;
}

.flat-select-check {
  width: 14px;
  height: 14px;
  color: var(--primary);
  flex-shrink: 0;
}
</style>
