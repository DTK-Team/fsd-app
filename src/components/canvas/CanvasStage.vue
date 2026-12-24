<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from "vue";
import type Konva from "konva";
import type { Context } from "konva/lib/Context";
import type { Shape } from "konva/lib/Shape";
import type { VueKonvaRef } from "vue-konva";
import type { ShapeNode } from "@drawteam/contract";
import type { BackendAdapter } from "../../adapters/backendAdapter";
import { useBoard } from "../../composables/useBoard";
import { useSelection } from "../../composables/useSelection";
import { useViewport } from "../../composables/useViewport";
import { useClipboard } from "../../composables/useClipboard";
import { useShortcuts } from "../../composables/useShortcuts";
import { useEditGuard } from "../../composables/useEditGuard";
import { useLayerOrder } from "../../composables/useLayerOrder";
import { useMarquee } from "../../composables/useMarquee";
import { useNodeTransform } from "../../composables/useNodeTransform";
import { blockSize, buildBlockNodes } from "../../lib/canvas/blocks/build";
import { findContainedNodes } from "../../lib/canvas/frame";
import { withGroupMembers } from "../../lib/canvas/group";
import { getBlock } from "../../lib/canvas/library";
import {
  CANVAS_COLORS,
  DRAG_DATA_TYPE,
  GRID_MIN_SCREEN_SPACING,
  GRID_SIZE,
} from "../../lib/canvas/tokens";
import NodeView from "./NodeView.vue";
import SelectionLayer from "./SelectionLayer.vue";
import CanvasContextMenu, { type MenuItem } from "./CanvasContextMenu.vue";

const props = withDefaults(
  defineProps<{ adapter: BackendAdapter; boardId: string; canEdit?: boolean }>(),
  // TODO(DRA-4): nối cờ quyền thật từ nhóm (Chí Trọng/adapter); hiện chỉ đọc cờ.
  { canEdit: true }
);
const emit = defineEmits<{ (e: "selection-change", ids: string[]): void }>();

const isMac = /Mac|iPhone|iPad/.test(navigator.platform);
const MOD = isMac ? "⌘" : "Ctrl+";

const containerRef = ref<HTMLDivElement | null>(null);
const stageRef = ref<VueKonvaRef<Konva.Stage> | null>(null);
const contentLayerRef = ref<VueKonvaRef<Konva.Layer> | null>(null);
const selectionLayerRef = ref<InstanceType<typeof SelectionLayer> | null>(null);
const size = ref({ width: 0, height: 0 });
const errorMessage = ref<string | null>(null);

const getStage = () => stageRef.value?.getNode() ?? null;
const getContentLayer = () => contentLayerRef.value?.getNode() ?? null;
// Không dùng selector "#id": Konva không hiểu escape CSS, id UUID bắt đầu bằng số sẽ không tìm thấy.
const nodeById = (id: string) =>
  getContentLayer()
    ?.getChildren()
    .find((child) => child.id() === id);

const board = useBoard(props.adapter, props.boardId);
const selection = useSelection(board.nodes);
const viewport = useViewport(getStage, `fsd.viewport.${props.boardId}`);
const guard = useEditGuard(() => props.canEdit);
const clipboard = useClipboard(board, selection, guard.ensureCanEdit);
const layerOrder = useLayerOrder(board, selection, guard.ensureCanEdit);
const withGroup = (ids: string[]) => withGroupMembers(ids, board.nodes.value);
const marqueeTool = useMarquee(getContentLayer, selection, withGroup);
const transform = useNodeTransform({
  board,
  selection,
  getStage,
  nodeById,
  ensureCanEdit: guard.ensureCanEdit,
  notify: guard.notify,
});

// ---------- Lưới đường kẻ (chỉ vẽ phần nhìn thấy, không tạo node) ----------
const gridConfig = computed(() => ({
  listening: false,
  stroke: CANVAS_COLORS.gridLine,
  strokeWidth: 1,
  strokeScaleEnabled: false, // nét luôn 1px màn hình
  visible: viewport.gridVisible.value,
  sceneFunc(ctx: Context, shape: Shape) {
    const stage = getStage();
    if (!stage) return;
    const s = stage.scaleX();
    const x0 = -stage.x() / s;
    const y0 = -stage.y() / s;
    const x1 = x0 + stage.width() / s;
    const y1 = y0 + stage.height() / s;
    // Thưa dần khi thu nhỏ để các đường không dày đặc.
    const step = GRID_SIZE * Math.max(1, Math.ceil(GRID_MIN_SCREEN_SPACING / (GRID_SIZE * s)));
    ctx.beginPath();
    for (let x = Math.floor(x0 / step) * step; x < x1; x += step) {
      ctx.moveTo(x, y0);
      ctx.lineTo(x, y1);
    }
    for (let y = Math.floor(y0 / step) * step; y < y1; y += step) {
      ctx.moveTo(x0, y);
      ctx.lineTo(x1, y);
    }
    ctx.strokeShape(shape);
  },
}));

// ---------- Vòng đời ----------
let resizeObserver: ResizeObserver | null = null;
onMounted(async () => {
  if (containerRef.value) {
    resizeObserver = new ResizeObserver(([entry]) => {
      size.value = { width: entry.contentRect.width, height: entry.contentRect.height };
    });
    resizeObserver.observe(containerRef.value);
  }
  try {
    await board.open();
  } catch (err: unknown) {
    errorMessage.value = err instanceof Error ? err.message : "Không thể mở board.";
  }
});
onBeforeUnmount(() => {
  resizeObserver?.disconnect();
  board.close();
});

watch(selection.ids, (ids) => emit("selection-change", ids));

// ---------- Chuột: chọn / marquee / pan ----------
let narrowOnClickId: string | null = null;

function nodeIdOf(target: Konva.Node): string | null {
  if (target === getStage()) return null;
  return target.findAncestor(".node", true)?.id() ?? null;
}

/** Shift/Ctrl + click: thêm hoặc bỏ cả cụm chứa khối. */
function toggleGroup(nodeId: string) {
  const members = withGroup([nodeId]);
  const others = selection.ids.value.filter((id) => !members.includes(id));
  selection.select(selection.has(nodeId) ? others : [...others, ...members]);
}

function onMouseDown(e: Konva.KonvaEventObject<MouseEvent>) {
  const stage = getStage();
  if (!stage) return;
  transform.resetDragged();
  narrowOnClickId = null;
  if (e.evt.button === 1) {
    e.evt.preventDefault();
    stage.startDrag(); // pan bằng chuột giữa
    return;
  }
  if (viewport.spaceHeld.value) return;
  if (e.target.findAncestor("Transformer", true)) return;
  const nodeId = nodeIdOf(e.target);
  const additive = e.evt.shiftKey || e.evt.ctrlKey || e.evt.metaKey;
  if (e.evt.button === 2) {
    if (nodeId && !selection.has(nodeId)) selection.select(withGroup([nodeId]));
    return;
  }
  if (nodeId) {
    if (additive) toggleGroup(nodeId);
    else if (!selection.has(nodeId)) selection.select(withGroup([nodeId]));
    else narrowOnClickId = nodeId; // click không kéo trong nhóm đang chọn => chọn riêng khối đó
    return;
  }
  if (!additive) selection.clear();
  marqueeTool.start(additive);
}

function onMouseUp() {
  if (narrowOnClickId && !transform.wasDragged()) selection.select([narrowOnClickId]);
  narrowOnClickId = null;
}

// Stage chỉ được tạo khi đã biết kích thước vùng chứa: khôi phục góc nhìn ngay lần đầu có stage.
const stopRestoreWatch = watch(stageRef, (ref) => {
  if (!ref) return;
  viewport.restore();
  stopRestoreWatch();
});

function onStageDragEnd(e: Konva.KonvaEventObject<DragEvent>) {
  if (e.target === getStage()) viewport.persist(); // pan xong thì lưu góc nhìn
}

function onStageDragMove(e: Konva.KonvaEventObject<DragEvent>) {
  if (e.target === getStage()) getStage()?.batchDraw(); // vẽ lại lưới khi pan
}

function onNodeDragMove(e: Konva.KonvaEventObject<DragEvent>) {
  transform.onDragMove(e);
  selectionLayerRef.value?.redraw(); // khung cụm đi theo khối đang kéo
}

function onWheel(e: Konva.KonvaEventObject<WheelEvent>) {
  menuPosition.value = null;
  viewport.onWheel(e);
}

// ---------- Tạo khối ----------
function viewCenterWorld() {
  const stage = getStage();
  if (!stage) return { x: 0, y: 0 };
  const s = stage.scaleX();
  return { x: (stage.width() / 2 - stage.x()) / s, y: (stage.height() / 2 - stage.y()) / s };
}

/** Vị trí đặt khối mới (góc trên-trái) trong frame đang chọn: giữa phần frame đang nhìn thấy, kẹp trong frame. */
function pointInsideFrame(frame: ShapeNode, size: { width: number; height: number }) {
  const stage = getStage();
  const s = stage?.scaleX() ?? 1;
  const view = stage
    ? {
        x0: -stage.x() / s,
        y0: -stage.y() / s,
        x1: (stage.width() - stage.x()) / s,
        y1: (stage.height() - stage.y()) / s,
      }
    : { x0: frame.x, y0: frame.y, x1: frame.x + frame.width, y1: frame.y + frame.height };
  const left = Math.max(frame.x, view.x0);
  const right = Math.min(frame.x + frame.width, view.x1);
  const top = Math.max(frame.y, view.y0);
  const bottom = Math.min(frame.y + frame.height, view.y1);
  // Frame nằm ngoài vùng nhìn: dùng chính frame.
  const visible = left < right && top < bottom;
  const cx = visible ? (left + right) / 2 : frame.x + frame.width / 2;
  const cy = visible ? (top + bottom) / 2 : frame.y + frame.height / 2;
  const clamp = (value: number, min: number, max: number) => Math.max(min, Math.min(value, max));
  return {
    x: clamp(cx - size.width / 2, frame.x, frame.x + frame.width - size.width),
    y: clamp(cy - size.height / 2, frame.y, frame.y + frame.height - size.height),
  };
}

/**
 * Frame đang làm việc: frame đang chọn, hoặc frame chứa khối đang chọn (để click liên tiếp vẫn vào cùng frame).
 * Frame khóa bị bỏ qua; frame mới thì không lồng vào frame.
 */
function activeFrame(): ShapeNode | null {
  const frames = board.sorted.value.filter((n) => n.kind === "frame" && !n.locked).reverse();
  for (const id of selection.ids.value) {
    const node = board.nodes.value.get(id);
    if (!node) continue;
    if (node.kind === "frame") return node.locked ? null : node;
    const host = frames.find((f) => findContainedNodes(f, [node]).length > 0);
    if (host) return host;
  }
  return null;
}

async function createBlockAt(blockId: string, point?: { x: number; y: number }) {
  const block = getBlock(blockId);
  if (!block || !guard.ensureCanEdit()) return;
  const isFrame = block.parts.some((part) => part.kind === "frame");
  const frame = !point && !isFrame ? activeFrame() : null;
  const target = point ?? (frame ? pointInsideFrame(frame, blockSize(block)) : viewCenterWorld());
  const nodes = buildBlockNodes(block, target, board.nodes.value.values());
  // TODO(DRA-4): contract chưa có lệnh batch; mỗi phần của element là một CreateShape.
  for (const node of nodes) await board.dispatch({ type: "CreateShape", node });
  selection.select(nodes.map((node) => node.id));
}

function toWorld(clientX: number, clientY: number) {
  const stage = getStage();
  if (!stage) return { x: 0, y: 0 };
  const rect = stage.container().getBoundingClientRect();
  const s = stage.scaleX();
  return { x: (clientX - rect.left - stage.x()) / s, y: (clientY - rect.top - stage.y()) / s };
}

function onDragOver(e: DragEvent) {
  if (e.dataTransfer?.types.includes(DRAG_DATA_TYPE)) e.preventDefault();
}

function onDrop(e: DragEvent) {
  const blockId = e.dataTransfer?.getData(DRAG_DATA_TYPE);
  if (!blockId || !getBlock(blockId)) return;
  e.preventDefault();
  void createBlockAt(blockId, toWorld(e.clientX, e.clientY));
}

// ---------- Hành động (menu + phím tắt) ----------
async function removeSelected() {
  if (!guard.ensureCanEdit()) return;
  const ids = selection.ids.value.filter((id) => board.nodes.value.get(id)?.locked === false);
  if (ids.length === 0) return;
  await board.dispatch({ type: "DeleteShapes", ids });
  selection.clear();
}

const actions = {
  copy: () => clipboard.copy(),
  paste: () => void clipboard.paste(),
  duplicate: () => void clipboard.duplicate(),
  remove: () => void removeSelected(),
  forward: () => void layerOrder.reorder("forward"),
  backward: () => void layerOrder.reorder("backward"),
  toFront: () => void layerOrder.reorder("front"),
  toBack: () => void layerOrder.reorder("back"),
};

useShortcuts({
  ...actions,
  paste: () => void actions.paste(),
  duplicate: () => void actions.duplicate(),
  escape: () => {
    if (!transform.cancelDrag()) selection.clear();
  },
});

// ---------- Context menu ----------
const menuPosition = ref<{ x: number; y: number } | null>(null);

function onContextMenu(e: Konva.KonvaEventObject<MouseEvent>) {
  e.evt.preventDefault();
  menuPosition.value = { x: e.evt.clientX, y: e.evt.clientY };
}

const menuItems = computed<MenuItem[]>(() => {
  const hasSelection = selection.ids.value.length > 0;
  const copyItem: MenuItem = {
    id: "copy",
    label: "Copy",
    hint: `${MOD}C`,
    disabled: !hasSelection,
  };
  if (!props.canEdit) return [copyItem]; // Can view: chỉ còn Copy
  const needsSelection = !hasSelection;
  return [
    copyItem,
    { id: "paste", label: "Paste", hint: `${MOD}V`, disabled: !clipboard.hasClipboard.value },
    { id: "duplicate", label: "Duplicate", hint: `${MOD}D`, disabled: needsSelection },
    // TODO(DRA-24): nối Group/Ungroup, Lock/Unlock, Hide/Show. TODO(DRA-19): Export Selected.
    { id: "group", label: "Group / Ungroup", disabled: true, separatorBefore: true },
    { id: "lock", label: "Lock / Unlock", disabled: true },
    { id: "hide", label: "Hide / Show", disabled: true },
    { id: "forward", label: "Bring Forward", hint: `${MOD}]`, disabled: needsSelection },
    { id: "backward", label: "Send Backward", hint: `${MOD}[`, disabled: needsSelection },
    { id: "front", label: "Bring to Front", disabled: needsSelection },
    { id: "back", label: "Send to Back", disabled: needsSelection },
    { id: "export", label: "Export Selected", disabled: true, separatorBefore: true },
    {
      id: "delete",
      label: "Delete",
      hint: "Del",
      disabled: needsSelection,
      danger: true,
      separatorBefore: true,
    },
  ];
});

function onMenuAction(id: string) {
  menuPosition.value = null;
  const map: Record<string, () => void> = {
    copy: actions.copy,
    paste: actions.paste as () => void,
    duplicate: actions.duplicate as () => void,
    forward: actions.forward,
    backward: actions.backward,
    front: actions.toFront,
    back: actions.toBack,
    delete: actions.remove,
  };
  map[id]?.();
}

const stageConfig = computed(() => ({ width: size.value.width, height: size.value.height }));
const draggableNodes = computed(() => props.canEdit && !viewport.spaceHeld.value);

defineExpose({
  createBlockAt,
  zoomIn: viewport.zoomIn,
  zoomOut: viewport.zoomOut,
  zoomTo: viewport.zoomTo,
  resetView: viewport.resetView,
  scale: viewport.scale,
  gridVisible: viewport.gridVisible,
});
</script>

<template>
  <div ref="containerRef" class="canvas-host" @dragover="onDragOver" @drop="onDrop">
    <p v-if="errorMessage" role="alert" class="canvas-error">{{ errorMessage }}</p>
    <v-stage
      v-if="size.width > 0 && size.height > 0"
      ref="stageRef"
      :config="stageConfig"
      @wheel="onWheel"
      @mousedown="onMouseDown"
      @mousemove="marqueeTool.update"
      @mouseup="onMouseUp"
      @dragmove="onStageDragMove"
      @dragend="onStageDragEnd"
      @contextmenu="onContextMenu"
    >
      <v-layer :config="{ listening: false }">
        <v-shape :config="gridConfig" />
      </v-layer>
      <v-layer
        ref="contentLayerRef"
        @dragstart="transform.onDragStart"
        @dragmove="onNodeDragMove"
        @dragend="transform.onDragEnd"
      >
        <NodeView
          v-for="node in board.sorted.value"
          :key="node.id"
          :node="node"
          :draggable="draggableNodes"
        />
      </v-layer>
      <SelectionLayer
        ref="selectionLayerRef"
        :ids="selection.ids.value"
        :nodes="board.nodes.value"
        :can-edit="canEdit"
        :marquee="marqueeTool.marquee.value"
        :resolve-node="nodeById"
        :get-scale="() => getStage()?.scaleX() ?? 1"
        @transformend="transform.onTransformEnd"
      />
      <!-- Layer awareness (con trỏ/ghost của peer) để trống: MockAdapter chưa có publishEphemeral. -->
      <v-layer :config="{ listening: false }" />
    </v-stage>
    <CanvasContextMenu
      v-if="menuPosition"
      :x="menuPosition.x"
      :y="menuPosition.y"
      :items="menuItems"
      @action="onMenuAction"
      @close="menuPosition = null"
    />
    <!-- TODO(DRA-4): Thư Lâm sẽ thêm ô Grid trong Inspector; nút này dùng chung cờ gridVisible. -->
    <button
      type="button"
      class="canvas-grid-toggle"
      :aria-pressed="viewport.gridVisible.value"
      @click="viewport.gridVisible.value = !viewport.gridVisible.value"
    >
      Lưới: {{ viewport.gridVisible.value ? "Bật" : "Tắt" }}
    </button>
    <div v-if="guard.toast.value" class="canvas-toast" role="status">{{ guard.toast.value }}</div>
  </div>
</template>

<style scoped>
.canvas-host {
  position: relative;
  width: 100%;
  height: 100%;
  min-height: 0;
  overflow: hidden;
  background: v-bind("CANVAS_COLORS.background");
}
.canvas-error {
  position: absolute;
  z-index: 1;
  margin: 8px;
  color: v-bind("CANVAS_COLORS.danger");
}
.canvas-grid-toggle {
  position: absolute;
  left: 12px;
  bottom: 12px;
  padding: 4px 10px;
  border: 1px solid #e4e4e7;
  border-radius: 6px;
  background: #fff;
  color: #18181b;
  font:
    12px system-ui,
    sans-serif;
  cursor: pointer;
}
.canvas-toast {
  position: absolute;
  bottom: 16px;
  left: 50%;
  transform: translateX(-50%);
  padding: 8px 14px;
  border-radius: 8px;
  background: #18181b;
  color: #fff;
  font:
    13px system-ui,
    sans-serif;
}
</style>
