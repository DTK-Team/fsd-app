<script setup lang="ts">
import { useLocale } from "../../composables/useLocale";
import { computed, onBeforeUnmount, onMounted, reactive, ref, watch } from "vue";
import { ArrowDown, ArrowUp, KeyRound, Plus, X } from "lucide-vue-next";
import ColumnTypeInput from "./ColumnTypeInput.vue";
import type { Column, Entity } from "../../lib/canvas/entity";

const props = defineProps<{ entity: Entity; left: number; top: number }>();
const { t } = useLocale();
const emit = defineEmits<{ preview: [entity: Entity]; save: [entity: Entity]; cancel: [] }>();

const FLAGS = [
  { key: "fk", label: "FK", title: "entity.fk" },
  { key: "unique", label: "U", title: "entity.unique" },
  { key: "nullable", label: "N", title: "entity.nullable" },
] as const;

const draft = reactive<Entity>({
  name: props.entity.name,
  columns: props.entity.columns.map((column) => ({ ...column })),
});
const root = ref<HTMLElement>();
let isDone = false;

// Bảng trên canvas đổi theo từng phím gõ.
watch(draft, () =>
  emit("preview", { name: draft.name, columns: draft.columns.map((column) => ({ ...column })) })
);

const position = computed(() => ({ left: `${props.left}px`, top: `${props.top}px` }));

function finish(save: boolean) {
  if (isDone) return;
  isDone = true;
  if (!save) return emit("cancel");
  const columns = draft.columns
    .map((column) => ({
      ...column,
      name: column.name.trim().normalize("NFC"),
      type: column.type.trim().normalize("NFC"),
    }))
    .filter((column) => column.name || column.type);
  emit("save", { name: draft.name.trim().normalize("NFC"), columns });
}

function addColumn(after = draft.columns.length - 1) {
  draft.columns.splice(after + 1, 0, { name: "", type: "" });
  void Promise.resolve().then(() => {
    root.value?.querySelectorAll<HTMLInputElement>("[data-column-name]")[after + 1]?.focus();
  });
}

function move(index: number, step: 1 | -1) {
  const [column] = draft.columns.splice(index, 1);
  draft.columns.splice(index + step, 0, column);
}

function toggle(column: Column, key: "pk" | "fk" | "unique" | "nullable") {
  column[key] = !column[key];
  // Khóa chính không thể rỗng.
  if (key === "pk" && column.pk) column.nullable = false;
}

// Đang gõ tiếng Việt thì Enter là chốt chữ, không phải thêm dòng.
function onEnter(event: KeyboardEvent, index: number) {
  if (!event.isComposing) addColumn(index);
}

function onOutsidePointer(event: PointerEvent) {
  if (!root.value?.contains(event.target as Node)) finish(true);
}

onMounted(() => {
  window.addEventListener("pointerdown", onOutsidePointer, true);
  root.value?.querySelector("input")?.focus();
});
onBeforeUnmount(() => window.removeEventListener("pointerdown", onOutsidePointer, true));
</script>

<template>
  <div
    ref="root"
    role="dialog"
    :aria-label="t('entity.dialog')"
    class="absolute z-40 w-[430px] rounded-lg border border-[var(--border-default)] bg-[var(--bg-app)] p-2.5 text-xs text-[var(--text-primary)] shadow-lg"
    :style="position"
    @keydown.stop
    @keydown.esc="finish(false)"
    @wheel.stop
    @dblclick.stop
  >
    <input
      v-model="draft.name"
      :aria-label="t('entity.name')"
      :placeholder="t('entity.name')"
      maxlength="80"
      class="mb-2 w-full rounded border border-[var(--border-default)] bg-transparent px-2 py-1 font-semibold outline-none focus:border-[var(--accent-primary)]"
    />
    <div class="max-h-72 space-y-1 overflow-y-auto">
      <div v-for="(column, index) in draft.columns" :key="index" class="flex items-center gap-1">
        <button
          type="button"
          :title="t('entity.pk')"
          :aria-pressed="Boolean(column.pk)"
          class="flex size-6 shrink-0 items-center justify-center rounded border border-[var(--border-default)]"
          :class="column.pk && 'bg-[var(--accent-primary)] text-white'"
          @click="toggle(column, 'pk')"
        >
          <KeyRound class="size-3.5" />
        </button>
        <input
          v-model="column.name"
          data-column-name
          :aria-label="t('entity.attribute')"
          :placeholder="t('entity.attribute')"
          maxlength="80"
          class="min-w-0 flex-1 rounded border border-[var(--border-default)] bg-transparent px-1.5 py-1 outline-none focus:border-[var(--accent-primary)]"
          @keydown.enter.prevent="onEnter($event, index)"
        />
        <ColumnTypeInput v-model="column.type" @enter="onEnter($event, index)" />
        <button
          v-for="flag in FLAGS"
          :key="flag.key"
          type="button"
          :title="t(flag.title)"
          :aria-pressed="Boolean(column[flag.key])"
          class="h-6 w-6 shrink-0 rounded border border-[var(--border-default)] text-[10px] font-semibold"
          :class="column[flag.key] && 'bg-[var(--accent-primary)] text-white'"
          @click="toggle(column, flag.key)"
        >
          {{ flag.label }}
        </button>
        <button
          type="button"
          :title="t('entity.moveUp')"
          :disabled="index === 0"
          @click="move(index, -1)"
        >
          <ArrowUp class="size-3.5" :class="index === 0 && 'opacity-30'" />
        </button>
        <button
          type="button"
          :title="t('entity.moveDown')"
          :disabled="index === draft.columns.length - 1"
          @click="move(index, 1)"
        >
          <ArrowDown class="size-3.5" :class="index === draft.columns.length - 1 && 'opacity-30'" />
        </button>
        <button type="button" :title="t('entity.remove')" @click="draft.columns.splice(index, 1)">
          <X class="size-3.5" />
        </button>
      </div>
    </div>
    <div class="mt-2 flex items-center justify-between">
      <button
        type="button"
        class="flex items-center gap-1 rounded px-1.5 py-1 font-medium text-[var(--accent-primary)]"
        @click="addColumn()"
      >
        <Plus class="size-3.5" /> {{ t("entity.add") }}
      </button>
      <button
        type="button"
        class="rounded bg-[var(--accent-primary)] px-3 py-1 font-medium text-white"
        @click="finish(true)"
      >
        {{ t("entity.done") }}
      </button>
    </div>
  </div>
</template>
