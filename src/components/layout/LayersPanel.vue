<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, ref, watch } from "vue";
import { ChevronRight, Eye, EyeOff, ListChevronsDownUp, Lock, LockOpen } from "lucide-vue-next";
import {
  ancestorsOfSelection,
  layerNodeIds,
  layerPreview,
  visibleLayerRows,
  type LayerItem,
} from "../../lib/canvas/layers";
import type { DropPosition, LayerMove } from "../../lib/canvas/layerMove";
import { MAX_FRAME_NAME_LENGTH } from "../../lib/inspector/propertyUtils";
import { useLocale } from "../../composables/useLocale";
import CanvasContextMenu, { type MenuItem } from "../canvas/CanvasContextMenu.vue";
import BlockThumbnail from "../toolbar/BlockThumbnail.vue";

const { t } = useLocale();
const isMac = /Mac|iPhone|iPad/.test(navigator.platform);
const MOD = isMac ? "⌘" : "Ctrl+";

const props = defineProps<{
  layers: LayerItem[];
  selectedIds: string[];
  canEdit: boolean;
  canGroup?: boolean;
  canUngroup?: boolean;
}>();
const emit = defineEmits<{
  (e: "select", ids: string[], additive: boolean): void;
  (e: "set-flags", ids: string[], flags: { locked?: boolean; visible?: boolean }): void;
  (e: "move", move: LayerMove): void;
  (e: "rename", nodeId: string, name: string): void;
  (e: "group"): void;
  (e: "ungroup"): void;
}>();

const INDENT = 18;
const ROW_START = 4;
const DRAG_TYPE = "application/x-fsd-layer";
const EDGE_RATIO = 0.28; // mép trên/dưới của dòng chứa: thả cạnh nó, phần giữa: thả vào trong
const OPEN_DELAY = 600; // ms dừng trên dòng đang thu gọn thì mở ra

const listRef = ref<HTMLElement | null>(null);
const expanded = ref<ReadonlySet<string>>(new Set());
const selection = computed(() => new Set(props.selectedIds));
const rows = computed(() => visibleLayerRows(props.layers, expanded.value, selection.value));

const previews = computed(
  () => new Map(rows.value.map(({ item }) => [item.id, layerPreview(item)]))
);

function toggle(id: string) {
  const next = new Set(expanded.value);
  if (!next.delete(id)) next.add(id);
  expanded.value = next;
}

// Chọn khối trên canvas: mở nhánh chứa khối và cuộn tới dòng đó.
watch(
  () => props.selectedIds,
  async () => {
    const parents = ancestorsOfSelection(props.layers, selection.value);
    if (parents.some((id) => !expanded.value.has(id))) {
      expanded.value = new Set([...expanded.value, ...parents]);
    }
    await nextTick();
    listRef.value?.querySelector('[aria-selected="true"]')?.scrollIntoView({ block: "nearest" });
  },
  { immediate: true }
);

const editingLayerId = ref<string | null>(null);
const editingLayerDraft = ref("");
const editingLayerComposing = ref(false);
const renameInputRef = ref<HTMLInputElement | HTMLInputElement[] | null>(null);

function canRenameLayer(item: LayerItem): boolean {
  return props.canEdit && !item.locked && item.icon === "frame" && item.nodeIds.length === 1;
}

function startLayerRename(item: LayerItem): void {
  if (!canRenameLayer(item)) return;
  editingLayerId.value = item.id;
  editingLayerDraft.value = item.label;
  editingLayerComposing.value = false;
  void nextTick(() => {
    const input = Array.isArray(renameInputRef.value)
      ? renameInputRef.value[0]
      : renameInputRef.value;
    input?.focus();
    input?.select();
  });
}

function cancelLayerRename(): void {
  editingLayerId.value = null;
  editingLayerDraft.value = "";
  editingLayerComposing.value = false;
}

function commitLayerRename(item: LayerItem): void {
  if (editingLayerId.value !== item.id) return;
  const trimmed = editingLayerDraft.value.trim().slice(0, MAX_FRAME_NAME_LENGTH);
  cancelLayerRename();
  if (!trimmed || trimmed === item.label) return;
  emit("rename", item.nodeIds[0], trimmed);
}

function onLayerRenameKeydown(e: KeyboardEvent, item: LayerItem): void {
  e.stopPropagation();
  if (e.isComposing || editingLayerComposing.value) return;
  if (e.key === "Enter") {
    e.preventDefault();
    commitLayerRename(item);
  } else if (e.key === "Escape") {
    e.preventDefault();
    cancelLayerRename();
  }
}

function onSelect(e: MouseEvent, item: LayerItem) {
  emit("select", item.nodeIds, e.shiftKey || e.ctrlKey || e.metaKey);
}

const focusedId = ref<string | null>(null);

const rovingTabIndex = (item: LayerItem, index: number) => {
  if (focusedId.value && rows.value.some((r) => r.item.id === focusedId.value)) {
    return item.id === focusedId.value ? 0 : -1;
  }
  const firstSelected = rows.value.find((r) => r.selected);
  if (firstSelected) return item.id === firstSelected.item.id ? 0 : -1;
  return index === 0 ? 0 : -1;
};

async function focusTreeRow(index: number) {
  const row = rows.value[index];
  if (!row) return;
  focusedId.value = row.item.id;
  await nextTick();
  const el = listRef.value?.querySelector<HTMLElement>(
    `[data-layer-id="${CSS.escape(row.item.id)}"]`
  );
  el?.focus();
}

function onTreeKeydown(e: KeyboardEvent, item: LayerItem, index: number) {
  if (e.target !== e.currentTarget) return;
  const key = e.key;
  if (key === "ArrowDown") {
    e.preventDefault();
    void focusTreeRow(Math.min(rows.value.length - 1, index + 1));
  } else if (key === "ArrowUp") {
    e.preventDefault();
    void focusTreeRow(Math.max(0, index - 1));
  } else if (key === "Home") {
    e.preventDefault();
    void focusTreeRow(0);
  } else if (key === "End") {
    e.preventDefault();
    void focusTreeRow(rows.value.length - 1);
  } else if (key === "ArrowRight" && item.children.length > 0) {
    e.preventDefault();
    if (!expanded.value.has(item.id)) {
      toggle(item.id);
    } else if (index + 1 < rows.value.length) {
      void focusTreeRow(index + 1);
    }
  } else if (key === "ArrowLeft") {
    e.preventDefault();
    if (item.children.length > 0 && expanded.value.has(item.id)) {
      toggle(item.id);
    } else {
      const currentDepth = rows.value[index]?.depth ?? 0;
      if (currentDepth > 0) {
        for (let i = index - 1; i >= 0; i--) {
          if (rows.value[i].depth < currentDepth) {
            void focusTreeRow(i);
            break;
          }
        }
      }
    }
  } else if (key === "Enter" || key === " ") {
    e.preventDefault();
    emit("select", item.nodeIds, e.shiftKey || e.ctrlKey || e.metaKey);
  }
}

// ---------- Kéo dòng tới chỗ khác ----------
const dragged = ref<LayerItem | null>(null);
const drop = ref<{ targetId: string; position: DropPosition } | null>(null);
let openTimer: ReturnType<typeof setTimeout> | undefined;

function onDragStart(e: DragEvent, item: LayerItem) {
  if (!props.canEdit || !e.dataTransfer) return e.preventDefault();
  e.dataTransfer.setData(DRAG_TYPE, item.id);
  e.dataTransfer.effectAllowed = "move";
  dragged.value = item;
}

function endDrag() {
  clearTimeout(openTimer);
  dragged.value = null;
  drop.value = null;
}
onBeforeUnmount(() => clearTimeout(openTimer));

function dropPosition(e: DragEvent, target: LayerItem): DropPosition {
  const { top, height } = (e.currentTarget as HTMLElement).getBoundingClientRect();
  const ratio = (e.clientY - top) / height;
  if (!target.canHold) return ratio < 0.5 ? "before" : "after";
  if (ratio < EDGE_RATIO) return "before";
  // Dòng đang mở: ngay dưới nó là các dòng con, nên thả ở đó cũng là thả vào trong.
  const isOpen = target.children.length > 0 && expanded.value.has(target.id);
  return ratio > 1 - EDGE_RATIO && !isOpen ? "after" : "inside";
}

function onDragOver(e: DragEvent, target: LayerItem) {
  const item = dragged.value;
  if (!item) return;
  e.preventDefault();
  if (drop.value?.targetId !== target.id) {
    clearTimeout(openTimer);
    if (target.children.length > 0 && !expanded.value.has(target.id) && target.id !== item.id) {
      openTimer = setTimeout(() => toggle(target.id), OPEN_DELAY);
    }
  }
  const position = dropPosition(e, target);
  if (drop.value?.targetId === target.id && drop.value.position === position) return;
  drop.value = { targetId: target.id, position };
}

/** Khoảng trống dưới danh sách: đưa xuống dưới cùng, ngoài mọi frame. */
function onDragOverEmpty(e: DragEvent) {
  const last = props.layers[props.layers.length - 1];
  if (!dragged.value || !last) return;
  e.preventDefault();
  clearTimeout(openTimer);
  drop.value = { targetId: last.id, position: "after" };
}

function onDrop(e: DragEvent) {
  const item = dragged.value;
  if (!item || !drop.value) return;
  e.preventDefault();
  if (drop.value.position === "inside") {
    expanded.value = new Set([...expanded.value, drop.value.targetId]);
  }
  emit("move", { itemId: item.id, ...drop.value });
  endDrag();
}

const dropClass = (item: LayerItem) =>
  drop.value?.targetId === item.id && dragged.value?.id !== item.id
    ? `drop-${drop.value.position}`
    : "";

/** Ẩn khối cha thì ẩn cả khối bên trong; khóa khối cha thì chỉ khóa chính nó, khối bên trong vẫn sửa được. */
const toggleVisible = (item: LayerItem) =>
  emit("set-flags", layerNodeIds(item), { visible: !item.visible });
const toggleLocked = (item: LayerItem) => emit("set-flags", item.nodeIds, { locked: !item.locked });

const lockTitle = ({ locked, isPart }: LayerItem) => {
  if (!isPart) return locked ? t("layers.unlock") : t("layers.lock");
  return locked ? t("layers.unlockPart") : t("layers.lockPart");
};

const displayLayerLabel = (item: LayerItem) =>
  item.icon === "group" && item.label === "Nhóm" ? t("layers.group") : item.label;

function rowClass(index: number) {
  const row = rows.value[index];
  if (!row.selected && !row.inSelected) return "rounded-md hover:bg-[var(--bg-surface)]";
  const next = rows.value[index + 1];
  return [
    row.selected ? "layer-selected rounded-t-md" : "layer-in-selected",
    next?.inSelected ? "" : "rounded-b-md",
  ];
}

const menuPosition = ref<{ x: number; y: number } | null>(null);

function onRowContextMenu(e: MouseEvent, item: LayerItem, selected: boolean) {
  if (!selected) emit("select", item.nodeIds, false);
  menuPosition.value = { x: e.clientX, y: e.clientY };
}

const menuItems = computed<MenuItem[]>(() => [
  {
    id: "group",
    label: t("ctx.group"),
    hint: `${MOD}G`,
    disabled: !props.canEdit || !props.canGroup,
  },
  {
    id: "ungroup",
    label: t("ctx.ungroup"),
    hint: `${MOD}Shift+G`,
    disabled: !props.canEdit || !props.canUngroup,
  },
]);

function onMenuAction(id: string) {
  menuPosition.value = null;
  if (id === "group") emit("group");
  else if (id === "ungroup") emit("ungroup");
}
</script>

<template>
  <div class="flex h-full min-h-0 flex-col">
    <div class="flex h-10 shrink-0 items-center justify-between pr-2 pl-4">
      <h2 class="text-xs font-semibold">{{ t("layers.title") }}</h2>
      <button
        type="button"
        :title="t('layers.collapseAll')"
        :aria-label="t('layers.collapseAll')"
        :disabled="expanded.size === 0"
        class="inline-flex h-7 w-7 cursor-pointer items-center justify-center rounded-md text-[var(--text-secondary)] transition hover:bg-[var(--bg-canvas)] hover:text-[var(--text-primary)] disabled:cursor-default disabled:opacity-40"
        @click="expanded = new Set()"
      >
        <ListChevronsDownUp class="h-4 w-4" />
      </button>
    </div>

    <p v-if="rows.length === 0" class="px-4 py-6 text-center text-xs text-[var(--text-secondary)]">
      {{ t("layers.empty") }}
    </p>
    <ul
      v-else
      ref="listRef"
      role="tree"
      aria-label="Layers"
      aria-multiselectable="true"
      class="min-h-0 flex-1 overflow-y-auto px-2 pt-0.5 pb-8"
      @dragover.self="onDragOverEmpty"
      @drop="onDrop"
      @dragend="endDrag"
    >
      <li
        v-for="({ item, depth, selected, inSelected }, index) in rows"
        :key="item.id"
        :data-layer-id="item.id"
        role="treeitem"
        :tabindex="rovingTabIndex(item, index)"
        :aria-level="depth + 1"
        :aria-selected="selected"
        :aria-expanded="item.children.length > 0 ? expanded.has(item.id) : undefined"
        class="group relative flex h-9 cursor-default items-center gap-1 pr-1.5 text-xs select-none focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-inset focus-visible:ring-[var(--accent-primary)]"
        :class="[rowClass(index), dropClass(item), { 'opacity-40': dragged?.id === item.id }]"
        :style="{
          paddingLeft: `${ROW_START + depth * INDENT}px`,
          '--indent': `${depth * INDENT}px`,
        }"
        :draggable="canEdit"
        @dragstart="onDragStart($event, item)"
        @dragover="onDragOver($event, item)"
        @focus="focusedId = item.id"
        @keydown="onTreeKeydown($event, item, index)"
        @click="onSelect($event, item)"
        @contextmenu.prevent.stop="onRowContextMenu($event, item, selected)"
      >
        <button
          v-if="item.children.length > 0"
          type="button"
          :aria-label="
            expanded.has(item.id)
              ? `${t('layers.collapse')} ${displayLayerLabel(item)}`
              : `${t('layers.expand')} ${displayLayerLabel(item)}`
          "
          class="inline-flex h-5 w-5 shrink-0 cursor-pointer items-center justify-center rounded text-[var(--text-secondary)] hover:text-[var(--text-primary)]"
          @click.stop="toggle(item.id)"
        >
          <ChevronRight
            class="h-3 w-3 transition-transform"
            :class="{ 'rotate-90': expanded.has(item.id) }"
          />
        </button>
        <span v-else class="w-5 shrink-0" />

        <span
          class="flex h-7 w-10 shrink-0 items-center justify-center overflow-hidden rounded border bg-[var(--bg-app)]"
          :class="[
            selected ? 'border-[var(--accent-primary)]' : 'border-[var(--border-default)]',
            { 'opacity-40': !item.visible },
          ]"
          aria-hidden="true"
        >
          <BlockThumbnail :block="previews.get(item.id)!" compact exact />
        </span>
        <input
          v-if="editingLayerId === item.id"
          ref="renameInputRef"
          v-model="editingLayerDraft"
          type="text"
          :maxlength="MAX_FRAME_NAME_LENGTH"
          class="h-6 min-w-0 flex-1 rounded border border-[var(--accent-primary)] bg-[var(--bg-app)] px-1.5 text-xs font-medium text-[var(--text-primary)] outline-none"
          @click.stop
          @dblclick.stop
          @contextmenu.stop
          @compositionstart="editingLayerComposing = true"
          @compositionend="editingLayerComposing = false"
          @keydown="onLayerRenameKeydown($event, item)"
          @blur="commitLayerRename(item)"
        />
        <span
          v-else
          class="min-w-0 flex-1 truncate pl-1"
          :class="[
            selected || (depth === 0 && !inSelected) ? 'font-semibold' : 'font-medium',
            { 'opacity-40': !item.visible },
          ]"
          :title="displayLayerLabel(item)"
          @dblclick.stop="startLayerRename(item)"
        >
          {{ displayLayerLabel(item) }}
        </span>

        <button
          type="button"
          :disabled="!canEdit"
          :title="lockTitle(item)"
          :aria-label="`${item.locked ? t('layers.unlock') : t('layers.lock')} ${displayLayerLabel(item)}`"
          class="layer-action"
          :class="{ 'is-on': item.locked }"
          @click.stop="toggleLocked(item)"
        >
          <component :is="item.locked ? Lock : LockOpen" class="h-3.5 w-3.5" />
        </button>
        <button
          type="button"
          :disabled="!canEdit"
          :title="item.visible ? t('layers.hide') : t('layers.show')"
          :aria-label="`${item.visible ? t('layers.hide') : t('layers.show')} ${displayLayerLabel(item)}`"
          class="layer-action"
          :class="{ 'is-on': !item.visible }"
          @click.stop="toggleVisible(item)"
        >
          <component :is="item.visible ? Eye : EyeOff" class="h-3.5 w-3.5" />
        </button>
      </li>
    </ul>

    <CanvasContextMenu
      v-if="menuPosition"
      :x="menuPosition.x"
      :y="menuPosition.y"
      :items="menuItems"
      @action="onMenuAction"
      @close="menuPosition = null"
    />
  </div>
</template>

<style scoped>
.layer-selected {
  background: color-mix(in srgb, var(--accent-primary) 16%, var(--bg-app));
}
.layer-in-selected {
  background: color-mix(in srgb, var(--accent-primary) 7%, var(--bg-app));
}
/* Vạch báo chỗ sẽ thả, thụt lề theo cấp của dòng. */
.drop-before::after,
.drop-after::after {
  position: absolute;
  right: 0;
  left: calc(var(--indent) + 4px);
  height: 2px;
  border-radius: 1px;
  background: var(--accent-primary);
  content: "";
  pointer-events: none;
}
.drop-before::after {
  top: -1px;
}
.drop-after::after {
  bottom: -1px;
}
.drop-inside {
  outline: 2px solid var(--accent-primary);
  outline-offset: -2px;
}
/* Khóa/mắt chỉ hiện khi rê chuột vào dòng, hoặc khi đang bật. */
.layer-action {
  display: inline-flex;
  width: 20px;
  height: 20px;
  flex-shrink: 0;
  align-items: center;
  justify-content: center;
  border-radius: 4px;
  color: var(--text-secondary);
  cursor: pointer;
  opacity: 0;
}
.layer-action.is-on,
.group:hover .layer-action,
.layer-action:focus-visible {
  opacity: 1;
}
.layer-action:hover {
  color: var(--text-primary);
}
.layer-action:disabled {
  cursor: not-allowed;
}
</style>
