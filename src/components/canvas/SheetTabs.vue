<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from "vue";
import { Plus } from "lucide-vue-next";
import type { BackendAdapter } from "../../adapters/backendAdapter";
import { useSheets } from "../../composables/useSheets";
import { SHEET_TITLE_MAX, validateSheetTitle, type Sheet } from "../../lib/canvas/sheets";
import { notify } from "../../lib/notify";
import CanvasContextMenu, { type MenuItem } from "./CanvasContextMenu.vue";

const props = defineProps<{
  adapter: BackendAdapter;
  boardId: string;
  activeId: string;
  canEdit: boolean;
}>();
const emit = defineEmits<{ (e: "select", sheetId: string): void }>();

const DRAG_TYPE = "application/x-fsd-sheet";

const { sheets, ready, add, rename, remove, move, countNodes } = useSheets(
  props.adapter,
  props.boardId,
  (message) => notify.error("Không thể cập nhật sheet", { description: message, id: "sheet-error" })
);

const stripRef = ref<HTMLElement | null>(null);

// Sheet đang mở không còn (vừa xóa, hoặc người khác xóa): sang sheet nằm cạnh nó.
let lastIndex = 0;
watch([sheets, ready, () => props.activeId], () => {
  if (!ready.value) return;
  const index = sheets.value.findIndex((sheet) => sheet.id === props.activeId);
  if (index >= 0) lastIndex = index;
  else emit("select", sheets.value[Math.min(lastIndex, sheets.value.length - 1)].id);
});

async function revealActive() {
  await nextTick();
  stripRef.value
    ?.querySelector('[aria-selected="true"]')
    ?.scrollIntoView({ block: "nearest", inline: "nearest" });
}
watch(() => [props.activeId, sheets.value.length], revealActive);
onMounted(revealActive);

const isAdding = ref(false);
async function handleAdd() {
  if (isAdding.value) return;
  isAdding.value = true;
  const id = await add();
  isAdding.value = false;
  if (id) emit("select", id);
}

// ---------- Đổi tên tại chỗ ----------
const editing = ref<{ id: string; title: string } | null>(null);
const inputRef = ref<HTMLInputElement[]>([]);

async function startRename(sheet: Sheet) {
  if (!props.canEdit) return;
  editing.value = { id: sheet.id, title: sheet.title };
  await nextTick();
  inputRef.value[0]?.select();
}

function commitRename() {
  const edit = editing.value;
  editing.value = null; // blur theo sau Enter sẽ không lưu lần hai
  const sheet = sheets.value.find((item) => item.id === edit?.id);
  if (!edit || !sheet || edit.title.trim() === sheet.title) return;
  const error = validateSheetTitle(
    edit.title,
    sheets.value.filter((item) => item.id !== edit.id)
  );
  if (error) {
    notify.warning("Tên sheet không hợp lệ", {
      description: error,
      id: "sheet-title-error",
    });
  } else {
    void rename(edit.id, edit.title.trim());
  }
}

function onRenameKey(e: KeyboardEvent) {
  if (e.isComposing) return; // Enter đang chốt chữ của bộ gõ
  if (e.key === "Enter") commitRename();
  else if (e.key === "Escape") editing.value = null;
}

// ---------- Menu chuột phải và xóa ----------
const menu = ref<{ x: number; y: number; sheet: Sheet } | null>(null);
const deleting = ref<Sheet | null>(null);
const cancelDeleteBtnRef = ref<HTMLButtonElement | null>(null);
const menuItems = computed<MenuItem[]>(() => [
  { id: "rename", label: "Đổi tên", disabled: !props.canEdit },
  {
    id: "delete",
    label: "Xóa sheet",
    danger: true,
    separatorBefore: true,
    disabled: !props.canEdit || sheets.value.length === 1,
  },
]);

function onDeleteKeydown(e: KeyboardEvent) {
  if (e.key !== "Escape") return;
  e.preventDefault();
  e.stopPropagation();
  deleting.value = null;
}

watch(deleting, async (next) => {
  if (next) {
    window.addEventListener("keydown", onDeleteKeydown, true);
    await nextTick();
    cancelDeleteBtnRef.value?.focus();
  } else {
    window.removeEventListener("keydown", onDeleteKeydown, true);
  }
});

onBeforeUnmount(() => {
  window.removeEventListener("keydown", onDeleteKeydown, true);
});

function onMenuAction(id: string) {
  const sheet = menu.value?.sheet;
  menu.value = null;
  if (!sheet) return;
  if (id === "rename") void startRename(sheet);
  else if (countNodes(sheet.id) === 0) void remove(sheet.id);
  else deleting.value = sheet;
}

function confirmDelete() {
  if (deleting.value) void remove(deleting.value.id);
  deleting.value = null;
}

// ---------- Kéo đổi thứ tự ----------
const draggedId = ref<string | null>(null);
/** Vị trí khe sẽ thả: 0 là trước tab đầu. */
const dropSlot = ref<number | null>(null);

function onDragStart(e: DragEvent, sheet: Sheet) {
  if (!props.canEdit || !e.dataTransfer) return e.preventDefault();
  e.dataTransfer.setData(DRAG_TYPE, sheet.id);
  e.dataTransfer.effectAllowed = "move";
  draggedId.value = sheet.id;
}

function onDragOver(e: DragEvent, index: number) {
  if (!draggedId.value) return;
  e.preventDefault();
  const { left, width } = (e.currentTarget as HTMLElement).getBoundingClientRect();
  dropSlot.value = e.clientX < left + width / 2 ? index : index + 1;
}

function onDrop(e: DragEvent) {
  const id = draggedId.value;
  if (!id || dropSlot.value === null) return;
  e.preventDefault();
  const from = sheets.value.findIndex((sheet) => sheet.id === id);
  void move(id, dropSlot.value > from ? dropSlot.value - 1 : dropSlot.value);
  endDrag();
}

function endDrag() {
  draggedId.value = null;
  dropSlot.value = null;
}

/** Nhiều sheet hơn bề ngang: lăn chuột trên thanh để cuộn ngang. */
function onWheel(e: WheelEvent) {
  const el = stripRef.value;
  if (el && e.deltaX === 0) el.scrollLeft += e.deltaY;
}
</script>

<template>
  <div
    class="flex h-8 shrink-0 items-stretch border-t border-[var(--border-default)] bg-[var(--bg-surface)] text-xs text-[var(--text-primary)] select-none"
  >
    <div
      ref="stripRef"
      class="sheet-strip flex min-w-0 items-stretch overflow-x-auto"
      role="tablist"
      aria-label="Sheet"
      @wheel.passive="onWheel"
      @drop="onDrop"
      @dragend="endDrag"
    >
      <div
        v-for="(sheet, index) in sheets"
        :key="sheet.id"
        role="tab"
        :tabindex="sheet.id === activeId ? 0 : -1"
        :aria-selected="sheet.id === activeId"
        :title="canEdit ? `${sheet.title} (nhấn đúp để đổi tên)` : sheet.title"
        :draggable="canEdit && editing?.id !== sheet.id"
        class="sheet-tab relative flex shrink-0 cursor-pointer items-center border-r border-[var(--border-default)] px-4 transition-colors"
        :class="[
          sheet.id === activeId
            ? 'is-active bg-[var(--bg-app)] font-semibold'
            : 'font-medium text-[var(--text-secondary)] hover:bg-[var(--bg-canvas)] hover:text-[var(--text-primary)]',
          {
            'opacity-40': draggedId === sheet.id,
            'drop-before': draggedId && dropSlot === index,
            'drop-after': draggedId && dropSlot === sheets.length && index === sheets.length - 1,
          },
        ]"
        @click="emit('select', sheet.id)"
        @keydown.enter.self="emit('select', sheet.id)"
        @dblclick="startRename(sheet)"
        @contextmenu.prevent="menu = { x: $event.clientX, y: $event.clientY, sheet }"
        @dragstart="onDragStart($event, sheet)"
        @dragover="onDragOver($event, index)"
      >
        <input
          v-if="editing?.id === sheet.id"
          ref="inputRef"
          v-model="editing.title"
          type="text"
          aria-label="Tên sheet"
          :maxlength="SHEET_TITLE_MAX"
          class="h-5 w-28 rounded border border-[var(--accent-primary)] bg-[var(--bg-app)] px-1 font-medium outline-none"
          @click.stop
          @dblclick.stop
          @blur="commitRename"
          @keydown.stop="onRenameKey"
        />
        <span v-else class="max-w-40 truncate">{{ sheet.title }}</span>
      </div>
    </div>
    <button
      type="button"
      title="Thêm sheet"
      aria-label="Thêm sheet"
      :disabled="!canEdit || !ready"
      class="inline-flex w-8 shrink-0 cursor-pointer items-center justify-center text-[var(--text-secondary)] transition hover:bg-[var(--bg-canvas)] hover:text-[var(--text-primary)] disabled:cursor-not-allowed disabled:opacity-40"
      @mousedown.prevent
      @click="handleAdd"
    >
      <Plus class="h-3.5 w-3.5" />
    </button>

    <CanvasContextMenu
      v-if="menu"
      :x="menu.x"
      :y="menu.y"
      :items="menuItems"
      @action="onMenuAction"
      @close="menu = null"
    />

    <div
      v-if="deleting"
      class="fixed inset-0 z-50 flex items-center justify-center bg-black/40 p-4"
      role="alertdialog"
      aria-modal="true"
      aria-labelledby="delete-sheet-title"
      @click.self="deleting = null"
    >
      <div
        class="w-full max-w-sm rounded-xl border border-[var(--border-default)] bg-[var(--bg-app)] p-5 shadow-lg"
      >
        <h3 id="delete-sheet-title" class="break-words text-base font-semibold">
          Xóa "{{ deleting.title }}"?
        </h3>
        <p class="mt-1 text-xs text-[var(--text-secondary)]">
          Mọi khối trong sheet này sẽ bị xóa và không hoàn tác được.
        </p>
        <div class="mt-4 flex justify-end gap-2">
          <button
            ref="cancelDeleteBtnRef"
            type="button"
            class="cursor-pointer rounded-md border border-[var(--border-default)] px-3 py-1.5 text-sm focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--accent-primary)]"
            @click="deleting = null"
          >
            Hủy
          </button>
          <button
            type="button"
            class="cursor-pointer rounded-md bg-[var(--danger-solid)] px-3 py-1.5 text-sm font-medium text-white focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--danger)] focus-visible:ring-offset-1"
            @click="confirmDelete"
          >
            Xóa sheet
          </button>
        </div>
      </div>
    </div>
  </div>
</template>

<style scoped>
.sheet-strip {
  scrollbar-width: none;
}
.sheet-tab.is-active::before {
  position: absolute;
  right: 0;
  bottom: 0;
  left: 0;
  height: 2px;
  background: var(--accent-primary);
  content: "";
}
.drop-before::after,
.drop-after::after {
  position: absolute;
  top: 4px;
  bottom: 4px;
  width: 2px;
  border-radius: 1px;
  background: var(--accent-primary);
  content: "";
}
.drop-before::after {
  left: 0;
}
.drop-after::after {
  right: 0;
}
</style>
