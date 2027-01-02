<script setup lang="ts">
import PeerHolds from "./PeerHolds.vue";
import SnapGuides from "./SnapGuides.vue";
import { useSnapping } from "../../composables/useSnapping";
import { useFrameScope } from "../../composables/useFrameScope";
import { heldNodes, type PeerHold } from "../../lib/canvas/peerHolds";
import { createNode, zIndexBelow } from "../../lib/canvas/defaults";
import { screenToWorld } from "../../lib/canvas/remoteCursor";
import { provideImageAssets } from "../../composables/useImageAssets";
import { IMAGE_TYPES, MAX_IMAGE_BYTES } from "../../lib/canvas/imageFile";
import { computed, nextTick, onBeforeUnmount, onMounted, ref, shallowRef, watch } from "vue";
import type Konva from "konva";
import type { Context } from "konva/lib/Context";
import type { VueKonvaRef } from "vue-konva";
import type { ShapeNode } from "@fsd/contract";
import type { BackendAdapter } from "../../adapters/backendAdapter";
import { useBoard } from "../../composables/useBoard";
import { useTextEditor } from "../../composables/useTextEditor";
import { useSelection } from "../../composables/useSelection";
import { useViewport } from "../../composables/useViewport";
import { useTheme } from "../../composables/useTheme";
import { useLocale } from "../../composables/useLocale";
import { MAX_FRAME_NAME_LENGTH } from "../../lib/inspector/propertyUtils";
import { renderKonvaLayerToPngBlob } from "../../lib/export/konvaPngRenderer";
import type { ExportBackground, ExportRect, ExportScale } from "../../lib/export/pngExport";
import { useConnectors, type HandleKey } from "../../composables/useConnectors";
import { useClipboard } from "../../composables/useClipboard";
import { useKeyPan } from "../../composables/useKeyPan";
import { useLayers } from "../../composables/useLayers";
import { useGrouping } from "../../composables/useGrouping";
import type { BoxBounds } from "../../lib/canvas/frame";
import { useQuickBar } from "../../composables/useQuickBar";
import { useStampTool } from "../../composables/useStampTool";
import { useShortcuts } from "../../composables/useShortcuts";
import { useDrawTool } from "../../composables/useDrawTool";
import { useEditGuard } from "../../composables/useEditGuard";
import { useLayerOrder } from "../../composables/useLayerOrder";
import { useMarquee } from "../../composables/useMarquee";
import { useNodeTransform } from "../../composables/useNodeTransform";
import {
  blockExtent,
  blockSize,
  centeredOrigin,
  buildBlockNodes,
} from "../../lib/canvas/blocks/build";
import {
  endPoints,
  findTargetAt,
  nearestPort,
  portsOf,
  indexByRef,
  isConnector,
  readConnector,
  refOf,
  resolveGeometry,
  writeConnector,
  targetBounds,
  type Point,
  routeBounds,
} from "../../lib/canvas/connector";
import { findContainedNodes, nodeBounds, type Bounds } from "../../lib/canvas/frame";
import { actorSpot, newFramesShift, isExclusiveFrame } from "../../lib/canvas/frameRules";
import { useZoomReveal } from "../../composables/useZoomReveal";
import { DETAIL_MIN_SCALE, filterVisibleNodes, nodesInBox } from "../../lib/canvas/cull";
import CanvasMiniMap from "./CanvasMiniMap.vue";
import FrameLayoutPicker from "./FrameLayoutPicker.vue";
import {
  DEVICES,
  PENDING_LAYOUT,
  PENDING_SIZE,
  deviceText,
  isPendingLayout,
  type DeviceId,
} from "../../lib/canvas/device";
import { minimapVisible, quickBarVisible } from "../../composables/useCanvasPanels";
import { rotateParts, resizeParts, withGroupMembers } from "../../lib/canvas/group";
import { canEditText } from "../../lib/canvas/textEdit";
import { isResponsiveTextNode, measureAutoTextSize } from "../../lib/canvas/measureText";
import { getBlock } from "../../lib/canvas/library";
import {
  buildDrawnNode,
  isDrawTool,
  isLineTool,
  type DrawToolId,
  type ToolId,
} from "../../lib/canvas/tools";
import {
  adoptIntoFrames,
  buildHierarchy,
  clipAreas,
  visibleArea,
  withFollowers,
} from "../../lib/canvas/hierarchy";
import { freedomOf, groupOf } from "../../lib/canvas/membership";
import { gridPositions, nextGridOffset, type GridView } from "../../lib/canvas/grid";
import { RULER_SIZE, type PeerPointer } from "../../lib/canvas/ruler";
import {
  CANVAS_COLORS,
  CONNECTOR_HANDLE_NAME,
  DRAG_DATA_TYPE,
  GRID_DOT_RADIUS,
  GRID_SIZE,
  MIN_NODE_SIZE,
} from "../../lib/canvas/tokens";
import ConnectorView from "./ConnectorView.vue";
import NodeView from "./NodeView.vue";
import StampGhost from "./StampGhost.vue";
import SelectionLayer from "./SelectionLayer.vue";
import TextEditorOverlay from "./TextEditorOverlay.vue";
import EntityCellInput from "./EntityCellInput.vue";
import EntityEditor from "./EntityEditor.vue";
import {
  ENTITY_FONT_SIZE,
  entityHeight,
  entityWidth,
  isEntity,
  readEntity,
  writeEntity,
  clampEntitySize,
  entityCell,
  entityTextAt,
  type Entity,
  type EntityField,
} from "../../lib/canvas/entity";
import { placePanel } from "../../lib/canvas/placePanel";
import type { LiveBox } from "../../lib/canvas/resizeText";
import CanvasRuler from "./CanvasRuler.vue";
import CanvasScrollbar from "./CanvasScrollbar.vue";
import CanvasToolbar from "./CanvasToolbar.vue";
import QuickBar from "./QuickBar.vue";
import CanvasContextMenu, { type MenuItem } from "./CanvasContextMenu.vue";

const props = withDefaults(
  defineProps<{
    adapter: BackendAdapter;
    /** Lựa chọn của người khác trong phòng, trên sheet đang mở. */
    peerHolds?: (PeerHold & { ids: string[] })[];
    boardId: string;
    /** Tên để nhớ góc nhìn; mỗi sheet một góc nhìn riêng. */
    viewKey?: string;
    canEdit?: boolean;
  }>(),
  // TODO(DRA-4): nối cờ quyền thật từ nhóm (Chí Trọng/adapter); hiện chỉ đọc cờ.
  { canEdit: true }
);
const emit = defineEmits<{
  (e: "selection-change", ids: string[]): void;
  (e: "undo"): void;
  (e: "redo"): void;
  /** Mở tab Layers ở bảng bên phải; bảng tự cuộn tới khối đang chọn. */
  (e: "show-layers"): void;
  (e: "jump-to-peer", peerId: string): void;
  (e: "export-selected"): void;
}>();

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
// Cache O(1) theo id; tự kiểm tra layer/id trước khi trả về để tránh node cũ sau unmount/cull.
const konvaNodeCache = new Map<string, Konva.Node>();
const nodeById = (id: string): Konva.Node | undefined => {
  const layer = getContentLayer();
  if (!layer) return undefined;
  const cached = konvaNodeCache.get(id);
  if (cached && cached.getLayer() === layer && cached.id() === id) {
    return cached;
  }
  konvaNodeCache.clear();
  const children = layer.getChildren();
  for (let i = 0; i < children.length; i += 1) {
    const child = children[i];
    const childId = child.id();
    if (childId) konvaNodeCache.set(childId, child);
  }
  return konvaNodeCache.get(id);
};

const board = useBoard(props.adapter, props.boardId);
const imageAssets = provideImageAssets(props.adapter, props.boardId);
const imageInput = ref<HTMLInputElement | null>(null);
let imageTargetId: string | null = null;

/** Nhấp đúp khối Hình ảnh: chọn tệp để gán vào khối đó. */
function pickImage(nodeId: string) {
  if (!guard.ensureCanEdit() || board.nodes.value.get(nodeId)?.locked) return;
  imageTargetId = nodeId;
  imageInput.value?.click();
}

/** Kiểm tra và lưu tệp ảnh vào board, rồi đưa `assetRef` cho `apply`. */
async function storeImage(file: File, apply: (assetRef: string) => Promise<unknown>) {
  if (!guard.ensureCanEdit()) return;
  const extension = IMAGE_TYPES[file.type];
  if (!extension || file.size > MAX_IMAGE_BYTES) {
    errorMessage.value = "Chỉ nhận ảnh PNG, JPG, GIF, WebP tối đa 10 MB.";
    return;
  }
  try {
    await apply(await imageAssets.add(file, extension));
    errorMessage.value = null;
  } catch (error) {
    errorMessage.value = `Không chèn được ảnh: ${String(error)}`;
  }
}

async function onImagePicked(event: Event) {
  const input = event.target as HTMLInputElement;
  const file = input.files?.[0];
  const id = imageTargetId;
  input.value = ""; // chọn lại đúng tệp cũ vẫn phải báo `change`
  if (!file || !id) return;
  await storeImage(file, (assetRef) =>
    board.dispatch({ type: "UpdateProps", id, patch: { assetRef } })
  );
}

/** Ảnh dán lớn hơn khung nhìn thì thu lại còn chừng này khung nhìn. */
const PASTED_IMAGE_VIEW_RATIO = 0.8;

/** Dán ảnh thành khối mới, tâm ở con trỏ (hoặc giữa khung nhìn), giữ đúng tỉ lệ. */
async function pasteImage(file: File) {
  const screen = hostPointer;
  await storeImage(file, async (assetRef) => {
    const bitmap = await createImageBitmap(file);
    // Đúng cỡ đã thấy trên màn hình: ảnh chụp tính theo điểm ảnh thật, canvas tính theo px CSS.
    const natural = {
      width: bitmap.width / window.devicePixelRatio,
      height: bitmap.height / window.devicePixelRatio,
    };
    const room = PASTED_IMAGE_VIEW_RATIO / view.value.scale;
    const fit = Math.min(
      1,
      (size.value.width * room) / natural.width,
      (size.value.height * room) / natural.height
    );
    const width = Math.max(MIN_NODE_SIZE, Math.round(natural.width * fit));
    const height = Math.max(MIN_NODE_SIZE, Math.round(natural.height * fit));
    bitmap.close();
    const center = screen ? screenToWorld(screen, view.value) : viewCenterWorld();
    const node = createNode(
      "image",
      { x: center.x - width / 2, y: center.y - height / 2 },
      board.nodes.value.values()
    );
    await insertNodes([{ ...node, width, height, assetRef }]);
  });
}
/** Khối người khác trong phòng đang chọn: mình không chọn, kéo hay sửa được. */
const heldBy = computed(() => heldNodes(props.peerHolds ?? [], board.nodes.value));
const selection = useSelection(board.nodes, (id) => !heldBy.value.has(id));
const isHeld = (id: string) => heldBy.value.has(id) && !selection.has(id);
const contentBounds = computed<Bounds | null>(() => {
  const list = board.sorted.value;
  let left = Infinity;
  let top = Infinity;
  let right = -Infinity;
  let bottom = -Infinity;
  let found = false;
  for (let i = 0; i < list.length; i += 1) {
    const node = list[i];
    if (!node.visible) continue;
    const b = nodeBounds(node);
    if (b.left < left) left = b.left;
    if (b.top < top) top = b.top;
    if (b.right > right) right = b.right;
    if (b.bottom > bottom) bottom = b.bottom;
    found = true;
  }
  return found ? { left, top, right, bottom } : null;
});
const hierarchy = computed(() => buildHierarchy(board.nodes.value.values()));
const viewport = useViewport(
  getStage,
  `fsd.viewport.${props.viewKey ?? props.boardId}`,
  () => contentBounds.value
);
const guard = useEditGuard(() => props.canEdit);
const clipboard = useClipboard(board, selection, guard.ensureCanEdit);
const layerOrder = useLayerOrder(board, selection, guard.ensureCanEdit);
const withGroup = (ids: string[]) => withGroupMembers(ids, board.nodes.value);
const frameScope = useFrameScope(() => board.nodes.value, selection.ids);
const marqueeTool = useMarquee(getContentLayer, selection, withGroup, (box) => {
  const sorted = board.sorted.value;
  return nodesInBox(
    sorted,
    { left: box.x, top: box.y, right: box.x + box.width, bottom: box.y + box.height },
    connectorBoundsOf(sorted)
  ).filter((id) => frameScope.isInScope(id) && !board.nodes.value.get(id)?.locked);
});
const connectors = useConnectors({
  board,
  selectedIds: selection.ids,
  ensureCanEdit: guard.ensureCanEdit,
  notify: guard.notify,
});
const snapping = useSnapping({ nodes: () => board.nodes.value, getStage, isHeld });
const transform = useNodeTransform({
  isHeld,
  snapping,
  board,
  selection,
  connectors,
  getStage,
  nodeById,
  ensureCanEdit: guard.ensureCanEdit,
  notify: guard.notify,
});

const textEditor = useTextEditor({
  board,
  selection,
  getStage,
  nodeById,
  canEdit: () => props.canEdit,
  ensureCanEdit: guard.ensureCanEdit,
  notify: guard.notify,
});

const drawTool = useDrawTool({
  getStage,
  ensureCanEdit: guard.ensureCanEdit,
  create: (tool, start, end) => void createDrawn(tool, start, end),
});
const quickBar = useQuickBar(guard.notify);
const stamp = useStampTool({
  getStage,
  view: computed(() => [viewport.scale.value, viewport.position.value]),
  ensureCanEdit: guard.ensureCanEdit,
  create: (blockId, point) => void createBlockAt(blockId, point),
});
function selectTool(tool: ToolId) {
  stamp.cancel();
  drawTool.setTool(tool);
}
function selectSlot(index: number) {
  const block = quickBar.blocks.value[index];
  if (!block) return;
  drawTool.setTool("select");
  stamp.toggle(block);
}
/** Hàm cắt cho từng khối nằm trong khối khác. Đọc quãng đang kéo lúc vẽ nên không phải dựng lại. */
const clips = computed(() => {
  const funcs = new Map<string, (ctx: Context, group: Konva.Container) => void>();
  /** Vùng còn thấy của khối, để ô nằm gọn trong đó khỏi phải cắt. */
  const areaOf = new Map<string, () => Bounds | null>();
  for (const [id, areas] of clipAreas(hierarchy.value)) {
    areaOf.set(id, () => visibleArea(areas, connectors.shift.value));
    funcs.set(id, (ctx, group) => {
      const area = visibleArea(areas, connectors.shift.value);
      if (!area) return ctx.rect(0, 0, 0, 0);
      // Vùng cắt tính theo canvas, còn ctx đang theo hệ toạ độ (có xoay, co giãn) của khối.
      const toLocal = group.getTransform().copy().invert();
      const { left, top, right, bottom } = area;
      const corners = [
        { x: left, y: top },
        { x: right, y: top },
        { x: right, y: bottom },
        { x: left, y: bottom },
      ].map((corner) => toLocal.point(corner));
      ctx.moveTo(corners[0].x, corners[0].y);
      for (const corner of corners.slice(1)) ctx.lineTo(corner.x, corner.y);
      ctx.closePath();
    });
  }
  return { funcs, areaOf };
});

/** Các phần của component theo khung đang kéo: chỉ để vẽ, thả chuột mới ghi vào dữ liệu. */
const resizePreview = shallowRef(new Map<string, ShapeNode>());

function onGroupPreview(ids: string[], from: BoxBounds, to: BoxBounds) {
  const parts = ids.flatMap((id) => board.nodes.value.get(id) ?? []);
  const { transforms: placements, fonts: fontUpdates } = resizeParts(parts, from, to);
  resizePreview.value = new Map(
    placements.map((placement) => {
      const base = board.nodes.value.get(placement.id)!;
      const nextFontSize = fontUpdates.get(placement.id);
      return [
        placement.id,
        nextFontSize !== undefined
          ? { ...base, ...placement, style: { ...base.style, fontSize: nextFontSize } }
          : { ...base, ...placement },
      ];
    })
  );
}

function onGroupResize(ids: string[], from: BoxBounds, to: BoxBounds) {
  resizePreview.value = new Map();
  void transform.onGroupResize(ids, from, to);
}

function onGroupRotatePreview(ids: string[], center: { x: number; y: number }, deltaDeg: number) {
  const parts = ids.flatMap((id) => board.nodes.value.get(id) ?? []);
  resizePreview.value = new Map(
    rotateParts(parts, center, deltaDeg).map((placement) => [
      placement.id,
      { ...board.nodes.value.get(placement.id)!, ...placement },
    ])
  );
}

function onGroupRotate(ids: string[], center: { x: number; y: number }, deltaDeg: number) {
  resizePreview.value = new Map();
  void transform.onGroupRotate(ids, center, deltaDeg);
}

function onTextPreview(id: string, { fontSize, ...box }: LiveBox) {
  const existing = board.nodes.value.get(id);
  if (!existing) return;
  const style = fontSize === undefined ? existing.style : { ...existing.style, fontSize };
  resizePreview.value = new Map([[id, { ...existing, ...box, style }]]);
}

function onTransformEnd(id: string, overrideBox?: LiveBox) {
  if (resizePreview.value.has(id)) resizePreview.value = new Map();
  void transform.onTransformEnd(id, overrideBox);
}

watch(selection.ids, () => {
  if (resizePreview.value.size > 0) resizePreview.value = new Map();
});

/** Dây nằm trong component đang đổi cỡ thì vẽ theo đầu dây mới. */
function geometryOf(id: string) {
  const draft = draftNode.value;
  const preview = resizePreview.value.get(id);
  const stored = connectors.geometries.value.get(id);
  if (!stored || (!preview && !draft)) return stored;
  const wire = preview ?? board.nodes.value.get(id);
  if (!wire || !isConnector(wire)) return stored;
  const all = new Map([...board.nodes.value, ...resizePreview.value]);
  if (draft) all.set(draft.id, draft);
  return resolveGeometry(wire, indexByRef(all.values()));
}

const ENTITY_EDITOR_WIDTH = 442;
const ENTITY_EDITOR_HEIGHT = 420;
const ENTITY_EDITOR_BASE = 100;
const ENTITY_EDITOR_ROW = 36;
const CONNECTOR_CULL_PAD = 28;
const NO_SELECTION: string[] = [];
const lingeringIds = shallowRef<ReadonlySet<string>>(new Set());
/** Đang xuất PNG: phải vẽ đủ mọi khối, không lọc theo camera hay mức zoom. */
const exportingCanvas = ref(false);
/** Hộp bao theo đường đi thật của từng dây, nới thêm `pad`. */
function connectorBoundsOf(nodes: readonly ShapeNode[], pad = 0) {
  const result = new Map<string, Bounds>();
  for (const node of nodes) {
    const geom = connectors.geometries.value.get(node.id);
    if (!geom) continue;
    const { left, top, right, bottom } = routeBounds(geom, readConnector(node).route);
    result.set(node.id, {
      left: left - pad,
      top: top - pad,
      right: right + pad,
      bottom: bottom + pad,
    });
  }
  return result;
}

/* Ba phần dưới không phụ thuộc camera: tách riêng để mỗi nhịp kéo canvas chỉ còn việc lọc. */
const keptSelection = computed(() => {
  const ids = selection.ids.value;
  if (ids.length === 0) return new Set<string>();
  const nodes = board.nodes.value;
  return new Set(withFollowers(withGroupMembers(ids, nodes), nodes));
});
const parentAnchors = computed(() => {
  const parentOf = new Map<string, string>();
  for (const unit of hierarchy.value.values()) {
    const anchor = unit.nodes[0]?.id;
    if (!anchor) continue;
    const parentAnchor = unit.parent?.nodes[0]?.id;
    if (parentAnchor) parentOf.set(anchor, parentAnchor);
    for (let i = 1; i < unit.nodes.length; i += 1) {
      parentOf.set(unit.nodes[i].id, anchor);
    }
  }

  return parentOf;
});
const culledConnectorBounds = computed(() =>
  connectorBoundsOf(board.sorted.value, CONNECTOR_CULL_PAD)
);

const renderedNodes = computed<ShapeNode[]>((previous) => {
  const sorted = board.sorted.value;
  if (exportingCanvas.value) return sorted;
  const editingId = textEditor.editing.value?.nodeId;
  const next = filterVisibleNodes({
    sorted,
    viewportWidth: size.value.width,
    viewportHeight: size.value.height,
    scale: viewport.scale.value,
    offsetX: viewport.position.value.x,
    offsetY: viewport.position.value.y,
    alwaysIncludeIds: new Set(editingId ? [editingId, ...lingeringIds.value] : lingeringIds.value),
    selectedIds: keptSelection.value,
    parentOf: parentAnchors.value,
    connectorBounds: culledConnectorBounds.value,
  });
  // Cùng danh sách thì giữ mảng cũ, để mỗi khung hình khi kéo không dựng lại cả canvas.
  const isSame =
    previous?.length === next.length && next.every((node, index) => node === previous[index]);
  return isSame ? previous : next;
});

/** Khối đang chọn mà không được vẽ thì không có gì để gắn khung chọn; vẽ lại thì gắn lại. */
const framedIds = computed(() => {
  const selected = new Set(selection.ids.value);
  return renderedNodes.value.some((node) => selected.has(node.id))
    ? selection.ids.value
    : NO_SELECTION;
});

useZoomReveal({
  scale: viewport.scale,
  nodes: board.sorted,
  rendered: renderedNodes,
  lingering: lingeringIds,
  isSelected: (id) => selection.ids.value.includes(id),
  getLayer: getContentLayer,
  viewCenter: () => ({
    x: (size.value.width / 2 - viewport.position.value.x) / viewport.scale.value,
    y: (size.value.height / 2 - viewport.position.value.y) / viewport.scale.value,
  }),
});

onBeforeUnmount(() => {
  clearTimeout(wheelIdle);
  konvaNodeCache.clear();
});

const isSelecting = computed(() => drawTool.tool.value === "select" && !stamp.block.value);
watch(drawTool.tool, (tool) => {
  viewport.handActive.value = tool === "hand";
});
watch(
  () => props.canEdit,
  (canEdit) => {
    if (canEdit) return;
    stamp.cancel();
    if (isDrawTool(drawTool.tool.value)) drawTool.setTool("select");
  }
);

interface FrameRenameState {
  nodeId: string;
  value: string;
  left: number;
  top: number;
  fontSize: number;
}

const frameRename = ref<FrameRenameState | null>(null);
const frameRenameComposing = ref(false);
const frameRenameInputRef = ref<HTMLInputElement | null>(null);

function openFrameRename(nodeId: string, labelNode: Konva.Node) {
  if (!guard.ensureCanEdit()) return;
  const node = board.nodes.value.get(nodeId);
  if (!node || node.kind !== "frame" || node.locked) return;
  const stage = getStage();
  if (!stage) return;
  const rect = stage.container().getBoundingClientRect();
  const origin = labelNode.getAbsoluteTransform().point({ x: 0, y: 0 });
  const scale = stage.scaleX();
  frameRename.value = {
    nodeId,
    value: node.name,
    left: rect.left + origin.x,
    top: rect.top + origin.y - 3,
    fontSize: Math.max(11, Math.min(18, 12 * scale)),
  };
  frameRenameComposing.value = false;
  void nextTick(() => {
    frameRenameInputRef.value?.focus();
    frameRenameInputRef.value?.select();
  });
}

function cancelFrameRename() {
  frameRename.value = null;
  frameRenameComposing.value = false;
}

function commitFrameRename() {
  const current = frameRename.value;
  if (!current) return;
  frameRename.value = null;
  frameRenameComposing.value = false;
  void renameLayer(current.nodeId, current.value);
}

function onFrameRenameKeydown(e: KeyboardEvent) {
  e.stopPropagation();
  if (e.isComposing || frameRenameComposing.value) return;
  if (e.key === "Enter") {
    e.preventDefault();
    commitFrameRename();
  } else if (e.key === "Escape") {
    e.preventDefault();
    cancelFrameRename();
  }
}

function editingFieldOf(nodeId: string): number | null {
  if (frameRename.value?.nodeId === nodeId) return 0;
  const state = textEditor.editing.value;
  return state?.nodeId === nodeId ? state.fieldIndex : null;
}

function onDoubleClick(e: Konva.KonvaEventObject<MouseEvent | TouchEvent>) {
  if (!isSelecting.value) return;
  const nodeId = nodeIdOf(e.target);
  if (!nodeId || isHeld(nodeId)) return;
  if (e.target.name() === "frame-label") {
    openFrameRename(nodeId, e.target);
    return;
  }
  if (board.nodes.value.get(nodeId)?.kind === "frame") {
    if (frameScope.entered.value !== nodeId) enterFrame(nodeId);
    return;
  }
  const target = board.nodes.value.get(nodeId);
  if (target && isEntity(target)) editEntityAt(target, e);
  else if (target?.kind === "image") pickImage(nodeId);
  else textEditor.open(nodeId);
}

// ---------- Sửa thực thể (ERD) ----------
const editedEntityId = ref<string | null>(null);
/** Thực thể đang sửa: chữ đang gõ, chưa lưu. */
const entityDraft = shallowRef<{ id: string; entity: Entity } | null>(null);
const fitEntity = (node: ShapeNode, entity: Entity) => {
  const fontSize = node.style.fontSize ?? ENTITY_FONT_SIZE;
  return {
    ...node,
    text: writeEntity(entity),
    ...clampEntitySize(
      Math.max(node.width, entityWidth(entity, fontSize)),
      entityHeight(entity, fontSize)
    ),
  };
};
const draftNode = computed(() => {
  const draft = entityDraft.value;
  const node = draft && board.nodes.value.get(draft.id);
  return draft && node ? fitEntity(node, draft.entity) : null;
});
const previewOf = (node: ShapeNode) =>
  resizePreview.value.get(node.id) ?? (draftNode.value?.id === node.id ? draftNode.value : node);

function previewEntity(id: string, entity: Entity) {
  entityDraft.value = { id, entity };
}

function closeEntityEditor() {
  editedEntityId.value = null;
  editedCell.value = null;
  entityDraft.value = null;
}

/** Nhấp đúng vào chữ thì sửa tại chỗ; nhấp chỗ khác thì mở bảng thuộc tính. */
function editEntityAt(node: ShapeNode, e: Konva.KonvaEventObject<MouseEvent | TouchEvent>) {
  if (node.locked || !guard.ensureCanEdit()) return;
  const point = e.target.getStage()?.getPointerPosition();
  const { x, y, scale } = view.value;
  const field =
    point &&
    entityTextAt(
      readEntity(node.text),
      node.width,
      node.style.fontSize ?? ENTITY_FONT_SIZE,
      { x: (point.x - x) / scale - node.x, y: (point.y - y) / scale - node.y },
      measureEntity(node),
      measureEntity(node, "bold")
    );
  if (field) editedCell.value = { id: node.id, field };
  else openEntityEditor(node);
}

let measureContext: CanvasRenderingContext2D | null = null;
function measureEntity(node: ShapeNode, weight = "") {
  measureContext ??= document.createElement("canvas").getContext("2d");
  const fontSize = node.style.fontSize ?? ENTITY_FONT_SIZE;
  const family = node.style.fontFamily ?? "sans-serif";
  return (text: string) => {
    if (!measureContext) return text.length * fontSize * 0.6;
    measureContext.font = `${weight} ${fontSize}px "${family}", sans-serif`;
    return measureContext.measureText(text).width;
  };
}

const editedCell = shallowRef<{ id: string; field: EntityField } | null>(null);
const readCell = (entity: Entity, field: EntityField) =>
  field.field === "title" ? entity.name : (entity.columns[field.index]?.[field.field] ?? "");
function writeCell(entity: Entity, field: EntityField, value: string): Entity {
  if (field.field === "title") return { ...entity, name: value };
  const columns = entity.columns.map((column, i) =>
    i === field.index ? { ...column, [field.field]: value } : column
  );
  return { ...entity, columns };
}
const cellEditor = computed(() => {
  const edited = editedCell.value;
  const stored = edited && board.nodes.value.get(edited.id);
  if (!edited || !stored || stored.locked || isHeld(stored.id)) return null;
  const node = previewOf(stored);
  const entity = readEntity(node.text);
  const fontSize = node.style.fontSize ?? ENTITY_FONT_SIZE;
  const cell = entityCell(entity, node.width, fontSize, edited.field, measureEntity(node));
  const { x, y, scale } = view.value;
  return {
    id: node.id,
    key: `${node.id}:${JSON.stringify(edited.field)}`,
    field: edited.field,
    box: {
      value: readCell(readEntity(stored.text), edited.field),
      left: (node.x + cell.x) * scale + x,
      top: (node.y + cell.y) * scale + y,
      width: cell.width * scale,
      height: cell.height * scale,
      fontSize: fontSize * scale,
    },
  };
});

function previewCell(id: string, field: EntityField, value: string) {
  const node = board.nodes.value.get(id);
  if (node) previewEntity(id, writeCell(readEntity(node.text), field, value));
}

function saveCell(id: string, field: EntityField, value: string) {
  const node = board.nodes.value.get(id);
  if (node) void saveEntity(id, writeCell(readEntity(node.text), field, value));
}

const editedEntity = computed(() => {
  const stored = editedEntityId.value ? board.nodes.value.get(editedEntityId.value) : undefined;
  if (!stored || stored.locked || isHeld(stored.id)) return null;
  const node = previewOf(stored);
  const { x, y, scale } = view.value;
  const entity = readEntity(stored.text);
  const rows = readEntity(node.text).columns.length;
  const target = {
    left: node.x * scale + x,
    top: node.y * scale + y,
    right: (node.x + node.width) * scale + x,
    bottom: (node.y + node.height) * scale + y,
  };
  // Cao theo số dòng, chừa sẵn hai dòng sẽ thêm.
  const height = Math.min(
    ENTITY_EDITOR_HEIGHT,
    ENTITY_EDITOR_BASE + (rows + 2) * ENTITY_EDITOR_ROW
  );
  const place = placePanel(target, { width: ENTITY_EDITOR_WIDTH, height }, size.value);
  return { id: node.id, entity, ...place };
});

function openEntityEditor(node: ShapeNode) {
  if (!node.locked && guard.ensureCanEdit()) editedEntityId.value = node.id;
}

async function saveEntity(id: string, entity: Entity) {
  editedEntityId.value = null;
  editedCell.value = null;
  const node = board.nodes.value.get(id);
  const isBlocked = !node || node.locked || isHeld(id) || !guard.ensureCanEdit();
  if (isBlocked || writeEntity(entity) === node.text) {
    entityDraft.value = null;
    return;
  }
  const { x, y, width, height, rotation, text } = fitEntity(node, entity);
  const placement = { id, x, y, width, height, rotation };
  // Tên lớp đi theo tên thực thể, trừ khi người dùng đã tự đặt tên khác.
  const wasNamedByEntity = node.name === readEntity(node.text).name;
  const name = wasNamedByEntity && entity.name ? entity.name : undefined;
  // Giữ chữ mới trên màn hình cho tới khi lưu xong, kẻo bảng nháy về chữ cũ.
  entityDraft.value = { id, entity };
  try {
    // Chữ, tên lớp và cỡ đi chung một lệnh để Hoàn tác một lần là về như trước.
    await board.dispatch({
      type: "CommitTransform",
      transforms: [{ ...placement, text, name }, ...connectors.followTransforms([placement], null)],
    });
  } finally {
    entityDraft.value = null;
  }
}

const { isDark } = useTheme();
const { t } = useLocale();

// ---------- Lưới chấm (chỉ vẽ phần nhìn thấy, không tạo node) ----------
let gridView: GridView | null = null;
let gridOffset = { x: 0, y: 0 };
// Vẽ theo điểm ảnh màn hình nên khoảng cách và cỡ chấm không đổi theo mức zoom.
const gridConfig = computed(() => {
  const dotColor = isDark.value ? "#3f3f3f" : CANVAS_COLORS.gridDot;
  return {
    listening: false,
    visible: viewport.gridVisible.value,
    sceneFunc(ctx: Context) {
      const stage = getStage();
      if (!stage) return;
      const view = { x: stage.x(), y: stage.y(), scale: stage.scaleX() };
      gridOffset = gridView ? nextGridOffset(gridOffset, gridView, view) : { x: view.x, y: view.y };
      gridView = view;
      const ratio = ctx.getCanvas().getPixelRatio();
      const radius = GRID_DOT_RADIUS * ratio;
      const xs = gridPositions(gridOffset.x, stage.width(), GRID_SIZE, ratio);
      const ys = gridPositions(gridOffset.y, stage.height(), GRID_SIZE, ratio);
      ctx.save();
      ctx.setTransform(1, 0, 0, 1, 0, 0);
      ctx.beginPath();
      for (const y of ys) {
        for (const x of xs) {
          ctx.moveTo(x + radius, y);
          ctx.arc(x, y, radius, 0, Math.PI * 2);
        }
      }
      ctx.fillStyle = dotColor;
      ctx.fill();
      ctx.restore();
    },
  };
});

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
    errorMessage.value = null;
  } catch (err: unknown) {
    const detail =
      err instanceof Error ? err.message : typeof err === "string" ? err : JSON.stringify(err);
    errorMessage.value = detail ? `Không thể mở board: ${detail}` : "Không thể mở board.";
  }
});
onBeforeUnmount(() => {
  resizeObserver?.disconnect();
  board.close();
});

watch(selection.ids, (ids) => emit("selection-change", ids));

// ---------- Chuột: chọn / marquee / pan ----------
let narrowOnClickId: string | null = null;

/** Vào trong frame và chọn luôn khối trên cùng đang nằm dưới con trỏ (nếu có). */
function enterFrame(frameId: string) {
  selection.clear();
  frameScope.entered.value = frameId;
  const point = getContentLayer()?.getRelativePointerPosition();
  if (!point) return;
  const under = [...board.sorted.value].reverse().find((node) => {
    if (!node.visible || isHeld(node.id) || !frameScope.isInScope(node.id)) return false;
    const { left, top, right, bottom } = nodeBounds(node);
    return point.x >= left && point.x <= right && point.y >= top && point.y <= bottom;
  });
  if (under) selection.select(withGroup([under.id]));
}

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
  if (viewport.panning.value) return;
  if (e.evt.button === 0 && (stamp.place() || drawTool.begin())) {
    selection.clear();
    return;
  }
  if (e.target.findAncestor("Transformer", true)) return;
  if (e.target.name() === CONNECTOR_HANDLE_NAME) return;
  let nodeId = nodeIdOf(e.target);
  const additive = e.evt.shiftKey || e.evt.ctrlKey || e.evt.metaKey;
  const { entered } = frameScope;
  if (nodeId && nodeId === entered.value && e.target.name() !== "frame-label") {
    // Nền của frame đã vào: frame đứng yên, kéo trên đó là quét chọn như trên nền canvas.
    nodeById(nodeId)?.stopDrag();
    if (e.evt.button === 2) return;
    nodeId = null;
  } else if (!nodeId || frameScope.isSealed(nodeId) || !frameScope.isInScope(nodeId)) {
    entered.value = null; // bấm ra ngoài frame
  }
  if (nodeId && isHeld(nodeId)) {
    guard.notify(`${heldBy.value.get(nodeId)!.name} đang chọn khối này.`);
    return;
  }
  if (e.evt.button === 2) {
    if (nodeId && !selection.has(nodeId)) selection.select(withGroup([nodeId]));
    return;
  }
  if (nodeId) {
    const isLocked = Boolean(board.nodes.value.get(nodeId)?.locked);
    // Khối bị khóa không kéo di chuyển được: kéo chuột trên đó để quét chọn các khối con nằm trên nó.
    if (isLocked && e.evt.button === 0) {
      if (!additive && !selection.has(nodeId)) selection.select(withGroup([nodeId]));
      marqueeTool.start(additive);
      return;
    }
    if (additive) toggleGroup(nodeId);
    else if (!selection.has(nodeId)) selection.select(withGroup([nodeId]));
    else if (!isLocked) narrowOnClickId = nodeId;
    return;
  }
  if (!additive) selection.clear();
  marqueeTool.start(additive);
}

function onMouseMove(e: Konva.KonvaEventObject<MouseEvent>) {
  stamp.track();
  drawTool.update(e.evt.shiftKey);
  marqueeTool.update();
}

function onMouseUp() {
  // Click không kéo vào khối đang chọn: thu hẹp về khối đó. Component ghép không tách rời được,
  // chỉ phần chữ chọn riêng được để sửa nội dung.
  if (narrowOnClickId && !transform.wasDragged()) {
    const node = board.nodes.value.get(narrowOnClickId);
    selection.select(
      canEditText(node) || !node || !groupOf(node) || freedomOf(node)
        ? [narrowOnClickId]
        : withGroup([narrowOnClickId])
    );
  }
  narrowOnClickId = null;
}

// Stage chỉ được tạo khi đã biết kích thước vùng chứa: khôi phục góc nhìn ngay lần đầu có stage.
const stopRestoreWatch = watch(stageRef, (ref) => {
  if (!ref) return;
  viewport.restore();
  stopRestoreWatch();
});

/**
 * Lớp ẩn để dò chuột trúng khối nào tốn ngang lần vẽ thật. Lúc đang kéo hay zoom không cần dò,
 * nên tắt đi: board nhiều khối đỡ được một nửa công vẽ mỗi khung hình.
 */
function setHitTesting(enabled: boolean) {
  const layer = getContentLayer();
  if (!layer || layer.listening() === enabled) return;
  layer.listening(enabled);
  if (enabled) layer.batchDraw(); // dựng lại lớp dò chuột theo góc nhìn mới
}

const WHEEL_IDLE_MS = 150;
let wheelIdle: ReturnType<typeof setTimeout> | undefined;

function onStageDragStart(e: Konva.KonvaEventObject<DragEvent>) {
  if (e.target === getStage()) setHitTesting(false);
}

function onStageDragEnd(e: Konva.KonvaEventObject<DragEvent>) {
  if (e.target !== getStage()) return;
  setHitTesting(true);
  viewport.persist(); // pan xong thì lưu góc nhìn
}

function onStageDragMove(e: Konva.KonvaEventObject<DragEvent>) {
  if (e.target === getStage()) getStage()?.batchDraw(); // vẽ lại lưới khi pan
}

function onNodeDragMove(e: Konva.KonvaEventObject<DragEvent>) {
  dragTick.value += 1;
  transform.onDragMove(e);
  selectionLayerRef.value?.redraw(true); // khung cụm đi theo khối đang kéo
}

function onWheel(e: WheelEvent) {
  menuPosition.value = null;
  setHitTesting(false);
  clearTimeout(wheelIdle);
  wheelIdle = setTimeout(() => setHitTesting(true), WHEEL_IDLE_MS);
  viewport.onWheel(e);
}

// ---------- Tạo khối ----------
function viewCenterWorld() {
  const stage = getStage();
  if (!stage) return { x: 0, y: 0 };
  const s = stage.scaleX();
  return { x: (stage.width() / 2 - stage.x()) / s, y: (stage.height() / 2 - stage.y()) / s };
}

const OUTSIDE_FRAME_GAP = 24;

/** Góc trên-trái để khối đứng ngay bên trái frame, ngang tầm giữa. */
function pointBesideFrame(frame: ShapeNode, size: { width: number; height: number }) {
  return {
    x: frame.x - OUTSIDE_FRAME_GAP - size.width,
    y: frame.y + (frame.height - size.height) / 2,
  };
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
  for (const id of selection.ids.value) {
    const node = board.nodes.value.get(id);
    if (!node) continue;
    let unit = hierarchy.value.get(refOf(node)) ?? null;
    while (unit && (!unit.isFrame || unit.nodes.some((part) => part.locked))) unit = unit.parent;
    const frame = unit?.nodes.find((part) => part.kind === "frame");
    if (frame) return frame;
  }
  return null;
}

/** Hai component đang chọn (theo thứ tự chọn) để bấm dây trong thư viện là nối luôn. */
function selectedPair(): [string, string] | null {
  const refs = new Set<string>();
  for (const id of selection.ids.value) {
    const node = board.nodes.value.get(id);
    if (!node || isConnector(node)) return null;
    refs.add(refOf(node));
  }
  const [from, to] = [...refs];
  return refs.size === 2 ? [from, to] : null;
}

/** Component duy nhất đang chọn, để bấm vòng tự nối trong thư viện là gắn luôn. */
function selectedOne(): [string, string] | null {
  const nodes = selection.ids.value.map((id) => board.nodes.value.get(id));
  if (nodes.some((node) => !node || isConnector(node))) return null;
  const refs = new Set(nodes.map((node) => refOf(node!)));
  const [ref] = refs;
  return refs.size === 1 ? [ref, ref] : null;
}

/** Dây vừa tạo: thả trúng khối thì dính vào khối, bấm khi đang chọn hai khối thì nối hai khối đó. */
function connectOnCreate(nodes: ShapeNode[], dropped: boolean): ShapeNode[] {
  if (nodes.length !== 1 || !isConnector(nodes[0])) return nodes;
  const node = nodes[0];
  const { from, to, ...rest } = readConnector(node);
  const all = [...board.nodes.value.values()];
  const isLoop = rest.route === "loop";
  let refs = dropped ? null : isLoop ? selectedOne() : selectedPair();
  if (dropped && isLoop) {
    const { x, y, width, rotation } = node;
    const points = endPoints({ x, y, length: width, rotation });
    const ref = findTargetAt(points.from, all) ?? findTargetAt(points.to, all) ?? "";
    refs = [ref, ref];
  } else if (dropped) {
    const { x, y, width, rotation } = node;
    const points = endPoints({ x, y, length: width, rotation });
    const fromRef = findTargetAt(points.from, all);
    // Hai đầu cùng nằm trong một khối: đường kẻ trang trí bên trong khối, không phải dây nối.
    const isInside = fromRef !== null && fromRef === findTargetAt(points.to, all);
    refs = isInside ? ["", ""] : [fromRef ?? "", findTargetAt(points.to, all, fromRef) ?? ""];
  }
  if (!refs) return nodes;
  // Vẽ hoặc thả đầu dây sát viền thì bắt luôn vào điểm gần nhất.
  const ends = endPoints({ x: node.x, y: node.y, length: node.width, rotation: node.rotation });
  const portAt = (ref: string, point: Point) =>
    dropped && ref && !isLoop ? nearestPort(ref, point, all) : undefined;
  const text = writeConnector({
    ...rest,
    from: { ...from, ref: refs[0] || null, port: portAt(refs[0], ends.from) },
    to: { ...to, ref: refs[1] || null, port: portAt(refs[1], ends.to) },
  });
  const geometry = resolveGeometry({ ...node, text }, indexByRef(all));
  return [
    {
      ...node,
      text,
      x: geometry.x,
      y: geometry.y,
      width: geometry.length,
      rotation: geometry.rotation,
    },
  ];
}

function onEndpointMove(id: string, side: HandleKey) {
  const point = getStage()?.getRelativePointerPosition();
  if (point) connectors.dragEndpoint(id, side, point);
}

async function createBlockAt(blockId: string, point?: { x: number; y: number }) {
  const block = getBlock(blockId);
  if (!block || !guard.ensureCanEdit()) return;
  // Gọi một Frame thì hỏi kiểu thiết bị trước rồi mới tạo.
  if (blockId === "frame") {
    await createPendingFrame(point ?? viewCenterWorld());
    return;
  }
  const isFrame = block.parts.some((part) => part.kind === "frame");
  const frame = !point && !isFrame ? activeFrame() : null;
  // Thả hay đặt bằng chuột: tâm element nằm đúng tại con trỏ.
  // Tác nhân đứng ngoài hệ thống: đang chọn khung hệ thống thì đặt cạnh khung.
  const isKeptOutside =
    frame !== null && !isExclusiveFrame(frame) && block.parts.some((part) => part.actor);
  const spot = point
    ? centeredOrigin(block, point)
    : !frame
      ? viewCenterWorld()
      : isKeptOutside
        ? pointBesideFrame(frame, blockSize(block))
        : pointInsideFrame(frame, blockSize(block));
  // Không chỉ chỗ bằng chuột thì tác nhân tự tìm chỗ ngoài hệ thống, không đè tác nhân khác.
  const isPlacedByApp = !point && block.parts.some((part) => part.actor);
  const target = isPlacedByApp
    ? actorSpot(spot, blockExtent(block), [...board.nodes.value.values()])
    : spot;
  const nodes = connectOnCreate(
    buildBlockNodes(block, target, board.nodes.value.values()).map((node) => {
      if (!isResponsiveTextNode(node)) return node;
      const fitted = measureAutoTextSize(node.text ?? "Text", node.style);
      return { ...node, width: fitted.width, height: fitted.height };
    }),
    Boolean(point)
  );
  await insertNodes(nodes);
}

/** Đặt một frame trống ra canvas; bảng chọn kiểu hiện ngay trong nó. */
async function createPendingFrame(center: Point) {
  if (!guard.ensureCanEdit()) return;
  const existing = [...board.nodes.value.values()];
  const node = createNode("frame", center, existing);
  const framed: ShapeNode = {
    ...node,
    ...PENDING_SIZE,
    x: Math.round(center.x - PENDING_SIZE.width / 2),
    y: Math.round(center.y - PENDING_SIZE.height / 2),
    text: PENDING_LAYOUT,
    // Nằm dưới cùng ngay từ đầu: đổi sang cỡ máy to hơn không phải xếp lại lớp bằng lệnh riêng.
    zIndex: zIndexBelow(existing),
  };
  await insertNodes([framed]);
}

/** Frame đã khóa hay đã có khối bên trong thì không đổi cỡ nữa: đổi là khối con rơi ra ngoài. */
const canChooseLayout = (node: ShapeNode) =>
  !node.locked && !isHeld(node.id) && !frameScope.occupied.value.has(node.id);

/** Đang kéo frame thì dữ liệu chưa đổi: bảng đọc vị trí trực tiếp từ Konva. */
const dragTick = ref(0);
const pendingLayouts = computed(() => {
  if (!props.canEdit) return [];
  void dragTick.value;
  const scale = viewport.scale.value;
  const { x, y } = viewport.position.value;
  return board.sorted.value
    .filter((node) => node.visible && isPendingLayout(node) && canChooseLayout(node))
    .map((node) => {
      const live = nodeById(node.id)?.position() ?? node;
      return {
        id: node.id,
        box: {
          left: live.x * scale + x,
          top: live.y * scale + y,
          width: node.width * scale,
          height: node.height * scale,
        },
      };
    });
});

/** Chọn xong: frame đó đổi sang đúng cỡ và vỏ máy, giữ nguyên tâm. */
async function applyLayout(id: string, device: DeviceId | null) {
  const node = board.nodes.value.get(id);
  if (!node || !canChooseLayout(node) || !guard.ensureCanEdit()) return;
  selection.select([id]);
  const preset = DEVICES.find((item) => item.id === device);
  if (!preset) {
    await board.dispatch({ type: "UpdateProps", id, patch: { text: null } });
    return;
  }
  const others = [...board.nodes.value.values()].filter((other) => other.id !== id);
  const sized: ShapeNode = {
    ...node,
    x: Math.round(node.x + (node.width - preset.width) / 2),
    y: Math.round(node.y + (node.height - preset.height) / 2),
    width: preset.width,
    height: preset.height,
    text: deviceText(preset.id),
  };
  // Cỡ mới có thể đè frame bên cạnh: dời sang chỗ trống gần nhất.
  const { dx, dy } = newFramesShift([sized], others);
  const placed = { ...sized, x: sized.x + dx, y: sized.y + dy };
  const { x, y, width, height, rotation } = placed;
  // Cỡ và kiểu đi chung một lệnh để Hoàn tác một lần là về đúng frame chờ chọn.
  await board.dispatch({
    type: "CommitTransform",
    transforms: [{ id, x, y, width, height, rotation, text: deviceText(preset.id) }],
  });
  // Vỏ máy to hơn khung nhìn thì thu camera lại cho thấy trọn.
  const scale = viewport.scale.value;
  if (height * scale > size.value.height || width * scale > size.value.width) {
    viewport.fitTo(nodeBounds(placed));
  }
}

async function insertNodes(nodes: ShapeNode[]) {
  // Frame mới rơi trúng frame khác thì đẩy cả cụm sang chỗ trống gần nhất.
  const { dx, dy } = newFramesShift(nodes, board.nodes.value.values());
  const placed =
    dx || dy ? nodes.map((node) => ({ ...node, x: node.x + dx, y: node.y + dy })) : nodes;
  const adopted = adoptIntoFrames(placed, board.nodes.value.values());
  await board.dispatch({ type: "CreateShapes", nodes: adopted });
  selection.select(adopted.map((node) => node.id));
  return adopted;
}

/** Khung mới bao quanh khối có sẵn: đưa xuống dưới để không che mất chúng. */
async function sendFrameBehind(frame: ShapeNode, existing: ShapeNode[]) {
  const below = { ...frame, zIndex: Number.NEGATIVE_INFINITY };
  const isNested = existing.some(
    (other) => other.kind === "frame" && findContainedNodes(other, [frame]).length > 0
  );
  if (!isNested && findContainedNodes(below, existing).length > 0) {
    await layerOrder.reorder("back");
  }
}

/** Vẽ xong bằng thanh công cụ: tạo khối, rồi mở ô gõ chữ nếu là Văn bản. */
async function createDrawn(tool: DrawToolId, start: Point, end: Point | null) {
  if (!guard.ensureCanEdit()) return;
  const existing = [...board.nodes.value.values()];
  // Bấm (không kéo) bằng công cụ Khung: chưa có cỡ, đặt frame chờ chọn.
  if (tool === "frame" && !end) return createPendingFrame(start);
  const rawDrawn = buildDrawnNode(tool, start, end, existing);
  if (!rawDrawn) return;
  const drawn =
    tool === "text" && !end
      ? { ...rawDrawn, ...measureAutoTextSize(rawDrawn.text ?? "Text", rawDrawn.style) }
      : rawDrawn;
  // Khung vẽ quanh khối có sẵn là để gom chúng lại, không che bằng bảng chọn.
  const asksLayout = tool === "frame" && findContainedNodes(drawn, existing).length === 0;
  const framed = asksLayout
    ? { ...drawn, text: PENDING_LAYOUT, zIndex: zIndexBelow(existing) }
    : drawn;
  const [node] = await insertNodes(connectOnCreate([framed], true));
  if (tool === "text") {
    await nextTick();
    textEditor.open(node.id);
  }
  if (tool === "frame" && !asksLayout) await sendFrameBehind(node, existing);
}

// ---------- Hình xem trước khi đang vẽ ----------
const previewStyle = {
  stroke: CANVAS_COLORS.accent,
  strokeWidth: 1.5,
  strokeScaleEnabled: false,
  listening: false,
};
const previewShape = computed(() => {
  const preview = drawTool.preview.value;
  if (!preview) return null;
  if (preview.type === "line") {
    return { is: "v-line", config: { ...previewStyle, points: preview.points } };
  }
  const { x, y, width, height } = preview;
  const style = { ...previewStyle, fill: CANVAS_COLORS.accentFill };
  if (preview.type === "ellipse") {
    const radius = { radiusX: width / 2, radiusY: height / 2 };
    return {
      is: "v-ellipse",
      config: { ...style, ...radius, x: x + width / 2, y: y + height / 2 },
    };
  }
  return { is: "v-rect", config: { ...style, x, y, width, height } };
});
/** Khối sẽ dính vào đầu đường đang vẽ. */
/** Điểm bắt dây đang hiện: khi kéo đầu dây, hoặc khi đang vẽ dây mới. */
const snapPorts = computed(() => {
  if (connectors.snapPorts.value.length > 0) return connectors.snapPorts.value;
  const draft = drawTool.draft.value;
  if (!draft || !isLineTool(draft.tool)) return [];
  const nodes = [...board.nodes.value.values()];
  const ref = findTargetAt(draft.end, nodes);
  if (!ref) return [];
  const port = nearestPort(ref, draft.end, nodes);
  return portsOf(ref, nodes).map((point, i) => ({ ...point, active: i === port }));
});

const drawSnapBounds = computed(() => {
  const draft = drawTool.draft.value;
  if (!draft || !isLineTool(draft.tool)) return null;
  const nodes = [...board.nodes.value.values()];
  const ref = findTargetAt(draft.end, nodes);
  if (!ref || ref === findTargetAt(draft.start, nodes)) return null;
  return targetBounds(ref, nodes);
});

function zoomToFit() {
  if (contentBounds.value) viewport.fitTo(contentBounds.value);
  else viewport.resetView();
}

function toWorld(clientX: number, clientY: number) {
  const stage = getStage();
  if (!stage) return { x: 0, y: 0 };
  const rect = stage.container().getBoundingClientRect();
  const s = stage.scaleX();
  return { x: (clientX - rect.left - stage.x()) / s, y: (clientY - rect.top - stage.y()) / s };
}

function onDragOver(e: DragEvent) {
  if (!e.dataTransfer?.types.includes(DRAG_DATA_TYPE)) return;
  e.preventDefault();
  stamp.dragOver(e);
}

function onDragLeave(e: DragEvent) {
  const host = e.currentTarget as HTMLElement;
  if (!host.contains(e.relatedTarget as Node | null)) stamp.leave();
}

function onDrop(e: DragEvent) {
  const blockId = e.dataTransfer?.getData(DRAG_DATA_TYPE);
  if (!blockId || !getBlock(blockId)) return;
  e.preventDefault();
  stamp.leave();
  void createBlockAt(blockId, toWorld(e.clientX, e.clientY));
}

// ---------- Hành động (menu + phím tắt) ----------
async function removeSelected() {
  if (!guard.ensureCanEdit()) return;
  selectWhole();
  const ids = selection.ids.value.filter((id) => board.nodes.value.get(id)?.locked === false);
  if (ids.length === 0) return;
  await board.dispatch({ type: "DeleteShapes", ids });
  selection.clear();
}

/**
 * Sao chép, xóa, đổi lớp áp dụng cho cả component, kể cả khi đang chọn riêng phần chữ, kèm những khối
 * nằm trong nó. Xóa Frame thì không kèm (giữ như trước); chép Frame thì useClipboard tự kèm.
 */
function selectWhole(withFrameContent = false) {
  const ids = withGroup(selection.ids.value);
  const isFramePart = (id: string) => {
    const node = board.nodes.value.get(id);
    return Boolean(node && hierarchy.value.get(refOf(node))?.isFrame);
  };
  const holders = ids.filter((id) => withFrameContent || !isFramePart(id));
  selection.select([...new Set([...ids, ...withFollowers(holders, board.nodes.value)])]);
}

function reorder(direction: Parameters<typeof layerOrder.reorder>[0]) {
  const before = selection.ids.value;
  selectWhole(true);
  void layerOrder.reorder(direction);
  selection.select(before);
}

const grouping = useGrouping({
  board,
  selection,
  ensureCanEdit: guard.ensureCanEdit,
  notify: guard.notify,
  isHeld: (id) => heldBy.value.has(id),
});

const actions = {
  group: () => void grouping.group(),
  ungroup: () => void grouping.ungroup(),
  toggleLock: () => void grouping.toggleLock(),
  copy: () => {
    const before = selection.ids.value;
    selectWhole();
    clipboard.copy();
    selection.select(before);
  },
  paste: () => void clipboard.paste(),
  duplicate: () => {
    selectWhole();
    void clipboard.duplicate();
  },
  remove: () => void removeSelected(),
  forward: () => reorder("forward"),
  backward: () => reorder("backward"),
  toFront: () => reorder("front"),
  toBack: () => reorder("back"),
};

const keyPan = useKeyPan(viewport.scrollBy);
/** Chọn mọi khối đang hiện của sheet, kể cả khối nằm ngoài vùng nhìn. */
function selectAll() {
  selectTool("select");
  const inScope = frameScope.entered.value ? frameScope.isInScope : () => true;
  selection.select(
    board.sorted.value.filter((node) => node.visible && inScope(node.id)).map((node) => node.id)
  );
}

/** Esc khi đang kéo: khung chọn cũng phải về chỗ cũ cùng khối. */
function cancelNodeDrag() {
  const cancelled = transform.cancelDrag();
  if (cancelled) selectionLayerRef.value?.redraw();
  return cancelled;
}

useShortcuts({
  ...actions,
  selectAll,
  paste: () => void actions.paste(),
  pasteImage: (file) => void pasteImage(file),
  duplicate: () => void actions.duplicate(),
  undo: () => {
    if (props.canEdit) emit("undo");
  },
  redo: () => {
    if (props.canEdit) emit("redo");
  },
  escape: () => {
    if (stamp.cancel() || drawTool.escape() || connectors.cancelEndpoint() || cancelNodeDrag())
      return;
    const frame = frameScope.entered.value;
    if (!frame) return selection.clear();
    frameScope.entered.value = null; // Esc trong frame: ra ngoài và chọn chính frame đó
    selection.select([frame]);
  },
  selectTool,
  selectSlot,
  isImeBackspace: keyPan.isImeBackspace,
});

/** Zoom đủ lớn mới vẽ nhãn frame và chi tiết vỏ máy; xuất PNG thì luôn vẽ đủ. */
const showDetail = computed(
  () => exportingCanvas.value || viewport.scale.value >= DETAIL_MIN_SCALE
);

/** Viền nét đứt quanh frame đang thao tác bên trong. */
const enteredFrameOutline = computed(() => {
  const id = frameScope.entered.value;
  const frame = id ? board.nodes.value.get(id) : undefined;
  if (!frame) return null;
  const { left, top, right, bottom } = nodeBounds(frame);
  return {
    x: left,
    y: top,
    width: right - left,
    height: bottom - top,
    stroke: CANVAS_COLORS.accent,
    strokeWidth: 1.5,
    strokeScaleEnabled: false,
    dash: [6 / viewport.scale.value, 4 / viewport.scale.value],
  };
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
    label: t("ctx.copy"),
    hint: `${MOD}C`,
    disabled: !hasSelection,
  };
  const layersItem: MenuItem = { id: "showLayers", label: t("ctx.showLayers") };
  const exportSelectedItem: MenuItem = {
    id: "export-selected",
    label: t("export.contextSelected"),
    disabled: !hasSelection,
    separatorBefore: true,
  };
  // Can view: chỉ còn các thao tác không ghi dữ liệu.
  if (!props.canEdit) return [copyItem, layersItem, exportSelectedItem];
  const needsSelection = !hasSelection;
  return [
    copyItem,
    {
      id: "paste",
      label: t("ctx.paste"),
      hint: `${MOD}V`,
      disabled: !clipboard.hasClipboard.value,
    },
    { id: "duplicate", label: t("ctx.duplicate"), hint: `${MOD}D`, disabled: needsSelection },
    {
      id: "group",
      label: t("ctx.group"),
      hint: `${MOD}G`,
      disabled: !grouping.canGroup.value,
      separatorBefore: true,
    },
    {
      id: "ungroup",
      label: t("ctx.ungroup"),
      hint: `${MOD}Shift+G`,
      disabled: !grouping.canUngroup.value,
    },
    {
      id: "toggleLock",
      label: grouping.isLocked.value ? t("ctx.unlock") : t("ctx.lock"),
      hint: `${MOD}Shift+L`,
      disabled: needsSelection,
    },
    layersItem,
    {
      id: "forward",
      label: t("ctx.bringForward"),
      hint: `${MOD}]`,
      disabled: needsSelection,
      separatorBefore: true,
    },
    { id: "backward", label: t("ctx.sendBackward"), hint: `${MOD}[`, disabled: needsSelection },
    { id: "front", label: t("ctx.toFront"), disabled: needsSelection },
    { id: "back", label: t("ctx.toBack"), disabled: needsSelection },
    exportSelectedItem,
    {
      id: "delete",
      label: t("ctx.delete"),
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
    "export-selected": () => emit("export-selected"),
    delete: actions.remove,
    group: actions.group,
    ungroup: actions.ungroup,
    toggleLock: actions.toggleLock,
    showLayers: () => emit("show-layers"),
  };
  map[id]?.();
}

const stageConfig = computed(() => ({ width: size.value.width, height: size.value.height }));
const draggableNodes = computed(
  () => props.canEdit && isSelecting.value && !viewport.panning.value
);

const peerPointers = { list: shallowRef<PeerPointer[]>([]) };
function setPeerPointers(list: PeerPointer[]) {
  peerPointers.list.value = list;
}
const rulerPointer = ref<{ x: number; y: number } | null>(null);
const rulerOffset = computed(() => (viewport.rulerVisible.value ? RULER_SIZE : 0));
const selectionBounds = computed<Bounds | null>(() => {
  if (!viewport.rulerVisible.value || selection.ids.value.length === 0) return null;
  let left = Infinity;
  let top = Infinity;
  let right = -Infinity;
  let bottom = -Infinity;
  for (const id of selection.ids.value) {
    const node = board.nodes.value.get(id);
    if (!node) continue;
    const b = nodeBounds(node);
    if (b.left < left) left = b.left;
    if (b.top < top) top = b.top;
    if (b.right > right) right = b.right;
    if (b.bottom > bottom) bottom = b.bottom;
  }
  return left <= right && top <= bottom ? { left, top, right, bottom } : null;
});

/** Vị trí chuột trên canvas (toạ độ màn hình), để dán ảnh đúng chỗ. */
let hostPointer: { x: number; y: number } | null = null;
function onHostPointerMove(e: PointerEvent) {
  if (!containerRef.value) return;
  const rect = containerRef.value.getBoundingClientRect();
  hostPointer = { x: e.clientX - rect.left, y: e.clientY - rect.top };
  if (viewport.rulerVisible.value) rulerPointer.value = hostPointer;
}

function onHostPointerLeave() {
  hostPointer = null;
  rulerPointer.value = null;
}

const { layers, selectLayer, setLayerFlags, moveLayer, renameLayer } = useLayers({
  isHeld,
  board,
  selection,
  connectors,
  ensureCanEdit: guard.ensureCanEdit,
  notify: guard.notify,
});

/** Khung nhìn hiện tại, để quy đổi con trỏ của người trong phòng. */
const view = computed(() => ({ scale: viewport.scale.value, ...viewport.position.value }));
async function setExportingCanvas(active: boolean): Promise<void> {
  if (exportingCanvas.value === active) return;
  exportingCanvas.value = active;
  if (active) {
    await nextTick();
  }
}

async function exportPngBlob(options: {
  rect: ExportRect;
  scale: ExportScale;
  background: ExportBackground;
  includeGrid: boolean;
  includeNodeIds: ReadonlySet<string> | null;
}): Promise<Blob> {
  const stage = getStage();
  const layer = getContentLayer();
  if (!stage || !layer) {
    throw new Error("PNG_STAGE_NOT_READY");
  }
  const toggledHere = !exportingCanvas.value;
  if (toggledHere) {
    exportingCanvas.value = true;
    await nextTick();
  }
  try {
    return await renderKonvaLayerToPngBlob({ stage, layer, ...options });
  } finally {
    if (toggledHere) {
      exportingCanvas.value = false;
    }
  }
}

function focusWorldPoint(worldX: number, worldY: number): void {
  const stage = getStage();
  if (!stage) return;
  const currentScale = stage.scaleX() || 1;
  const nextX = size.value.width / 2 - worldX * currentScale;
  const nextY = size.value.height / 2 - worldY * currentScale;
  stage.position({ x: nextX, y: nextY });
  stage.batchDraw();
  viewport.persist();
}

defineExpose({
  view,
  setPeerPointers,
  panToCenter: viewport.panToCenter,
  createBlockAt,
  layers,
  nodes: board.sorted,
  setExportingCanvas,
  exportPngBlob,
  focusWorldPoint,
  selectLayer,
  setLayerFlags,
  moveLayer,
  renameLayer,
  group: actions.group,
  ungroup: actions.ungroup,
  canGroup: grouping.canGroup,
  canUngroup: grouping.canUngroup,
  zoomIn: viewport.zoomIn,
  zoomOut: viewport.zoomOut,
  zoomTo: viewport.zoomTo,
  resetView: viewport.resetView,
  scale: viewport.scale,
  viewportPosition: viewport.position,
  gridVisible: viewport.gridVisible,
  rulerVisible: viewport.rulerVisible,
});
</script>

<template>
  <div
    ref="containerRef"
    class="canvas-host"
    :style="{ '--ruler-offset': `${rulerOffset}px` }"
    :class="{
      'is-drawing':
        (isDrawTool(drawTool.tool.value) || stamp.block.value) && !viewport.panning.value,
    }"
    @dragover="onDragOver"
    @dragleave="onDragLeave"
    @drop="onDrop"
    @wheel="onWheel"
    @pointermove="onHostPointerMove"
    @pointerleave="onHostPointerLeave"
  >
    <p v-if="errorMessage" role="alert" class="canvas-error">{{ errorMessage }}</p>
    <input
      ref="imageInput"
      type="file"
      :accept="Object.keys(IMAGE_TYPES).join(',')"
      hidden
      @change="onImagePicked"
    />
    <v-stage
      v-if="size.width > 0 && size.height > 0"
      ref="stageRef"
      :config="stageConfig"
      @mousedown="onMouseDown"
      @mousemove="onMouseMove"
      @mouseup="onMouseUp"
      @mouseleave="stamp.leave"
      @dblclick="onDoubleClick"
      @dbltap="onDoubleClick"
      @dragstart="onStageDragStart"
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
        <template v-for="node in renderedNodes" :key="node.id">
          <ConnectorView
            v-if="geometryOf(node.id)"
            :node="resizePreview.get(node.id) ?? node"
            :geometry="geometryOf(node.id)!"
            :draggable="draggableNodes && !isHeld(node.id)"
            :editing-field="editingFieldOf(node.id)"
            :sealed="frameScope.isSealed(node.id)"
          />
          <NodeView
            v-else
            :node="previewOf(node)"
            :instant="resizePreview.has(node.id)"
            :clip-func="clips.funcs.get(node.id)"
            :clip-area="clips.areaOf.get(node.id)"
            :detail="showDetail"
            :sealed="frameScope.isSealed(node.id)"
            :draggable="draggableNodes && !isHeld(node.id)"
            :editing-field="editingFieldOf(node.id)"
          />
        </template>
      </v-layer>
      <SelectionLayer
        ref="selectionLayerRef"
        :ids="textEditor.editing.value ? [] : framedIds"
        :nodes="board.nodes.value"
        :can-edit="canEdit && isSelecting"
        :handles="textEditor.editing.value || !isSelecting ? [] : connectors.handles.value"
        :snap-bounds="connectors.snapBounds.value ?? drawSnapBounds"
        :snap-resize="snapping.resize"
        :snap-ports="snapPorts"
        :marquee="marqueeTool.marquee.value"
        :resolve-node="nodeById"
        :get-scale="() => getStage()?.scaleX() ?? 1"
        @transformend="onTransformEnd"
        @text-preview="onTextPreview"
        @group-resize="onGroupResize"
        @group-preview="onGroupPreview"
        @group-rotate="onGroupRotate"
        @group-rotate-preview="onGroupRotatePreview"
        @endpoint-move="onEndpointMove"
        @endpoint-drop="connectors.dropEndpoint"
        @via-remove="connectors.removeVia"
      />
      <v-layer :config="{ listening: false }">
        <v-rect v-if="enteredFrameOutline" :config="enteredFrameOutline" />
        <PeerHolds :held="heldBy" :nodes="board.nodes.value" :scale="viewport.scale.value" />
        <SnapGuides :guides="snapping.guides.value" :scale="viewport.scale.value" />
        <component :is="previewShape.is" v-if="previewShape" :config="previewShape.config" />
        <StampGhost :ghost="stamp.ghost" />
      </v-layer>
    </v-stage>
    <template v-if="viewport.scrollAxes.value">
      <CanvasScrollbar
        orientation="horizontal"
        :axis="viewport.scrollAxes.value.x"
        :offset="rulerOffset"
        @scroll="viewport.scrollTo('x', $event)"
      />
      <CanvasScrollbar
        orientation="vertical"
        :axis="viewport.scrollAxes.value.y"
        :offset="rulerOffset"
        @scroll="viewport.scrollTo('y', $event)"
      />
    </template>
    <CanvasRuler
      v-if="viewport.rulerVisible.value && size.width > 0 && size.height > 0"
      :width="size.width"
      :height="size.height"
      :scale="viewport.scale.value"
      :offset-x="viewport.position.value.x"
      :offset-y="viewport.position.value.y"
      :pointer-x="rulerPointer?.x ?? null"
      :pointer-y="rulerPointer?.y ?? null"
      :selection-bounds="selectionBounds"
      :peers="peerPointers.list"
      @reset-view="viewport.resetView"
      @jump-to-peer="emit('jump-to-peer', $event)"
    />
    <EntityCellInput
      v-if="cellEditor"
      :key="cellEditor.key"
      v-bind="cellEditor.box"
      :label="t(cellEditor.field.field === 'type' ? 'entity.type' : 'entity.cell')"
      @preview="previewCell(cellEditor.id, cellEditor.field, $event)"
      @save="saveCell(cellEditor.id, cellEditor.field, $event)"
      @cancel="closeEntityEditor"
    />
    <EntityEditor
      v-if="editedEntity"
      :key="editedEntity.id"
      :entity="editedEntity.entity"
      :left="editedEntity.left"
      :top="editedEntity.top"
      @preview="previewEntity(editedEntity.id, $event)"
      @save="saveEntity(editedEntity.id, $event)"
      @cancel="closeEntityEditor"
    />
    <TextEditorOverlay
      v-if="textEditor.editing.value"
      :key="`${textEditor.editing.value.nodeId}-${textEditor.editing.value.fieldIndex}`"
      :state="textEditor.editing.value"
      :commit="textEditor.commit"
      @cancel="textEditor.cancel"
    />
    <input
      v-if="frameRename"
      ref="frameRenameInputRef"
      v-model="frameRename.value"
      type="text"
      :maxlength="MAX_FRAME_NAME_LENGTH"
      :aria-label="t('props.renameFrame')"
      class="fixed z-50 min-w-[120px] rounded border border-[var(--accent-primary)] bg-[var(--bg-app)] px-1.5 py-0.5 font-medium text-[var(--text-primary)] shadow-sm outline-none"
      :style="{
        left: `${frameRename.left}px`,
        top: `${frameRename.top}px`,
        fontSize: `${frameRename.fontSize}px`,
      }"
      @compositionstart="frameRenameComposing = true"
      @compositionend="frameRenameComposing = false"
      @keydown="onFrameRenameKeydown"
      @blur="commitFrameRename"
    />
    <CanvasContextMenu
      v-if="menuPosition"
      :x="menuPosition.x"
      :y="menuPosition.y"
      :items="menuItems"
      @action="onMenuAction"
      @close="menuPosition = null"
    />
    <QuickBar
      v-if="quickBarVisible"
      :blocks="quickBar.blocks.value"
      :active-id="stamp.block.value?.id ?? null"
      :collapsed="quickBar.collapsed.value"
      @select="selectSlot"
      @assign="quickBar.assign"
      @remove="quickBar.remove"
      @toggle-collapsed="quickBar.toggleCollapsed"
    />
    <CanvasMiniMap
      v-if="minimapVisible && size.width > 0 && size.height > 0"
      :nodes="board.sorted.value"
      :geometries="connectors.geometries.value"
      :selected-ids="selection.ids.value"
      :peers="peerPointers.list.value"
      :scale="viewport.scale.value"
      :position="viewport.position.value"
      :view-size="size"
      :inset="rulerOffset"
      @navigate="focusWorldPoint"
    />
    <FrameLayoutPicker
      v-for="pending in pendingLayouts"
      :key="pending.id"
      :box="pending.box"
      @choose="applyLayout(pending.id, $event)"
    />
    <CanvasToolbar
      :tool="stamp.block.value ? null : drawTool.tool.value"
      :scale="viewport.scale.value"
      :can-edit="canEdit"
      @select-tool="selectTool"
      @zoom-in="viewport.zoomIn"
      @zoom-out="viewport.zoomOut"
      @zoom-to="viewport.zoomTo"
      @zoom-fit="zoomToFit"
    />
  </div>
</template>

<style scoped>
.canvas-host {
  position: relative;
  width: 100%;
  height: 100%;
  min-height: 0;
  overflow: hidden;
  background: var(--bg-canvas);
}
.canvas-host.is-drawing :deep(canvas) {
  cursor: crosshair;
}
.canvas-error {
  position: absolute;
  z-index: 1;
  margin: 8px;
  color: var(--danger);
}
</style>
