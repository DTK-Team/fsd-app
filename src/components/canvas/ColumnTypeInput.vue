<script setup lang="ts">
import { useLocale } from "../../composables/useLocale";
import { computed, nextTick, onBeforeUnmount, ref } from "vue";
import { Check, ChevronDown } from "lucide-vue-next";

/*
 * Ô kiểu dữ liệu: gõ tự do hoặc chọn trong danh sách. Tự vẽ thay cho `datalist` vì danh sách của
 * trình duyệt không chỉnh kiểu được và mỗi webview hiện một khác.
 */
const TYPES = [
  "Integer",
  "Text",
  "Date",
  "DateTime",
  "Money",
  "Boolean",
  "VARCHAR(50)",
  "NVARCHAR(100)",
];
const ITEM_HEIGHT = 28;
const MENU_PADDING = 10;
const MENU_WIDTH = 148;
const GAP = 4;

const model = defineModel<string>({ required: true });
const { t } = useLocale();
const emit = defineEmits<{ enter: [event: KeyboardEvent] }>();

const field = ref<HTMLElement>();
const input = ref<HTMLInputElement>();
const menu = ref<HTMLElement>();
const place = ref<{ left: number; top: number } | null>(null);
const active = ref(-1);
/** Chỉ lọc sau khi người dùng gõ; vừa mở thì hiện đủ. */
const typed = ref(false);

const options = computed(() => {
  const query = typed.value ? model.value.trim().toLowerCase() : "";
  return TYPES.filter((type) => type.toLowerCase().includes(query));
});
const isOpen = computed(() => place.value !== null && options.value.length > 0);

function open(filter = false) {
  const box = field.value?.getBoundingClientRect();
  if (!box) return;
  typed.value = filter;
  active.value = filter ? 0 : options.value.indexOf(model.value);
  const height = options.value.length * ITEM_HEIGHT + MENU_PADDING;
  const below = box.bottom + GAP;
  // Không đủ chỗ phía dưới thì mở lên trên.
  const top = below + height > window.innerHeight ? box.top - GAP - height : below;
  place.value = { left: Math.min(box.left, window.innerWidth - MENU_WIDTH - GAP), top };
  window.addEventListener("scroll", onScroll, true);
}

function close() {
  place.value = null;
  window.removeEventListener("scroll", onScroll, true);
}

// Bảng cuộn thì ô đã dời đi, danh sách đứng yên sẽ lệch.
function onScroll(event: Event) {
  if (!menu.value?.contains(event.target as Node)) close();
}

function choose(type: string) {
  model.value = type;
  close();
}

function step(direction: 1 | -1) {
  if (!isOpen.value) return open();
  const count = options.value.length;
  active.value = (Math.max(active.value, direction > 0 ? -1 : 0) + direction + count) % count;
  void nextTick(() =>
    menu.value?.querySelector('[aria-selected="true"]')?.scrollIntoView({ block: "nearest" })
  );
}

function onEnter(event: KeyboardEvent) {
  // Đang gõ tiếng Việt thì Enter là chốt chữ.
  if (event.isComposing) return;
  const picked = isOpen.value ? options.value[active.value] : undefined;
  if (picked) return choose(picked);
  close();
  emit("enter", event);
}

// Esc đóng danh sách trước, không hủy cả bảng sửa.
function onEscape(event: KeyboardEvent) {
  if (!isOpen.value) return;
  event.stopPropagation();
  close();
}

function toggle() {
  if (isOpen.value) return close();
  input.value?.focus();
  open();
}

onBeforeUnmount(close);
</script>

<template>
  <div ref="field" class="relative w-28 shrink-0">
    <input
      ref="input"
      v-model="model"
      role="combobox"
      :aria-label="t('entity.type')"
      :aria-expanded="isOpen"
      autocomplete="off"
      :placeholder="t('entity.typeShort')"
      maxlength="40"
      class="w-full rounded border border-[var(--border-default)] bg-transparent py-1 pl-1.5 pr-5 outline-none focus:border-[var(--accent-primary)]"
      @click="open()"
      @input="open(true)"
      @blur="close"
      @keydown.down.prevent="step(1)"
      @keydown.up.prevent="step(-1)"
      @keydown.enter.prevent="onEnter"
      @keydown.esc="onEscape"
    />
    <button
      type="button"
      tabindex="-1"
      :aria-label="t('entity.typePick')"
      class="absolute inset-y-0 right-0 flex w-5 items-center justify-center text-[var(--text-secondary)]"
      @pointerdown.prevent="toggle"
    >
      <ChevronDown class="size-3.5 transition-transform" :class="isOpen && 'rotate-180'" />
    </button>
    <ul
      v-if="isOpen && place"
      ref="menu"
      role="listbox"
      class="fixed z-50 max-h-60 overflow-y-auto rounded-lg border border-[var(--border-default)] bg-[var(--bg-app)] p-1 shadow-xl"
      :style="{ left: `${place.left}px`, top: `${place.top}px`, width: `${MENU_WIDTH}px` }"
      @pointerdown.prevent
    >
      <li
        v-for="(type, index) in options"
        :key="type"
        role="option"
        :aria-selected="index === active"
        class="flex h-7 cursor-pointer items-center justify-between rounded-md px-2"
        :class="[
          index === active && 'bg-[var(--accent-primary)]/10',
          type === model && 'font-semibold text-[var(--accent-primary)]',
        ]"
        @pointerenter="active = index"
        @click="choose(type)"
      >
        {{ type }}
        <Check v-if="type === model" class="size-3.5" />
      </li>
    </ul>
  </div>
</template>
