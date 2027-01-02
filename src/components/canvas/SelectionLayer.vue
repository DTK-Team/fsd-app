<script setup lang="ts">
import { isEntity } from "../../lib/canvas/entity";
import { canScaleNodeFont } from "../../lib/canvas/group";
import { resizeWithText, type LiveBox } from "../../lib/canvas/resizeText";
import type { ScreenBox } from "../../composables/useSnapping";
import { nodeBounds } from "../../lib/canvas/frame";
import { clampResize, isExclusiveFrame } from "../../lib/canvas/frameRules";
import { unionBounds, type BoxBounds } from "../../lib/canvas/frame";
import { computed, nextTick, ref, watch } from "vue";
import type Konva from "konva";
import type { Context } from "konva/lib/Context";
import type { Shape } from "konva/lib/Shape";
import type { VueKonvaRef } from "vue-konva";
import type { ShapeNode } from "@fsd/contract";
import { isConnector } from "../../lib/canvas/connector";
import type { HandleKey } from "../../composables/useConnectors";
import type { Bounds } from "../../lib/canvas/frame";
import { TEXT_FIELD_NAME } from "../../lib/canvas/textEdit";
import { ICON_FONT_FAMILY } from "../../lib/canvas/blocks/icons";
import { isResponsiveTextNode, measureWrappedTextHeight } from "../../lib/canvas/measureText";
import { freedomOf } from "../../lib/canvas/membership";
import { selectedGroups } from "../../lib/canvas/group";
import {
  CANVAS_COLORS,
  CONNECTOR_HANDLE_NAME,
  MAX_LINE_THICKNESS,
  MAX_NODE_SIZE,
  MIN_NODE_SIZE,
  ROTATE_ENABLED,
  SELECTION_STROKE_WIDTH,
} from "../../lib/canvas/tokens";
import { isEllipseShape } from "../../lib/canvas/shapes";

const props = defineProps<{
  ids: string[];
  nodes: Map<string, ShapeNode>;
  canEdit: boolean;
  marquee: { x: number; y: number; width: number; height: number } | null;
  /** Chốt kéo của dây nối đang chọn: hai đầu, và điểm gấp nếu là dây nhiều đoạn. */
  handles: {
    id: string;
    side: HandleKey;
    kind: "end" | "via" | "add";
    x: number;
    y: number;
    attached: boolean;
  }[];
  snapBounds: Bounds | null;
  /** Chỉnh khung đang đổi cỡ cho hít vào khối khác. */
  snapResize: (ids: string[], oldBox: ScreenBox, newBox: ScreenBox) => ScreenBox;
  /** Điểm bắt dây của khối sắp được nối. */
  snapPorts: { x: number; y: number; active: boolean }[];
  resolveNode: (id: string) => Konva.Node | undefined;
  getScale: () => number;
}>();
const emit = defineEmits<{
  (
    e: "transformend",
    id: string,
    overrideBox?: { x: number; y: number; width: number; height: number }
  ): void;
  (
    e: "text-preview",
    id: string,
    box: { x: number; y: number; width: number; height: number }
  ): void;
  (e: "group-resize", ids: string[], from: BoxBounds, to: BoxBounds): void;
  (e: "group-preview", ids: string[], from: BoxBounds, to: BoxBounds): void;
  (e: "group-rotate", ids: string[], center: { x: number; y: number }, deltaDeg: number): void;
  (
    e: "group-rotate-preview",
    ids: string[],
    center: { x: number; y: number },
    deltaDeg: number
  ): void;
  (e: "endpoint-move", id: string, side: HandleKey): void;
  (e: "endpoint-drop"): void;
  (e: "via-remove", id: string, side: HandleKey): void;
}>();

// Mỗi khối được chọn có một Transformer riêng: multi-select hiện từng khung, không gộp một hộp lớn.
const transformers = new Map<string, VueKonvaRef<Konva.Transformer>>();
function setRef(id: string, el: unknown) {
  if (el) transformers.set(id, el as VueKonvaRef<Konva.Transformer>);
  else transformers.delete(id);
}

// Khối locked không resize được (DRA-24 làm UI khóa).
// Khối khóa không đổi cỡ được; dây nối dùng chốt hai đầu thay cho khung.
const isResizable = (node: ShapeNode | undefined) => node?.locked === false && !isConnector(node);

// Component ghép có một khung chung; phần chữ đang chọn riêng có thêm khung nhỏ, không resize được.
const groups = computed(() => selectedGroups(props.ids, props.nodes));
const visibleIds = computed(() => {
  const selected = new Set(props.ids);
  const whole = new Set(groups.value.filter((ids) => ids.every((id) => selected.has(id))).flat());
  return props.ids.filter((id) => !whole.has(id) && isResizable(props.nodes.get(id)));
});

/**
 * Hộp sát phần nhìn thấy của khối. Khung chữ thường rộng hơn chữ, nên khối chữ chỉ tính phần có chữ,
 * để viền chọn khớp với component.
 */
function visibleRect(node: Konva.Node) {
  const relativeTo = node.getLayer() ?? undefined;
  const data = props.nodes.get(node.id());
  const box = node.getClientRect({ relativeTo, skipStroke: true });
  const text = (node as Konva.Group).findOne<Konva.Text>(`.${TEXT_FIELD_NAME}`);
  if (data?.kind !== "text" || data.rotation !== 0 || !text?.text()) return box;
  const width = Math.min(box.width, text.getTextWidth());
  const height = Math.min(box.height, text.textArr.length * text.fontSize());
  const freeX = box.width - width;
  const freeY = box.height - height;
  const align = text.align();
  const vertical = text.verticalAlign();
  return {
    x: box.x + (align === "center" ? freeX / 2 : align === "right" ? freeX : 0),
    y: box.y + (vertical === "middle" ? freeY / 2 : vertical === "bottom" ? freeY : 0),
    width,
    height,
  };
}

/** Component chọn trọn, không phần nào khóa: có một khung chung với chốt đổi cỡ. */
const resizableGroups = computed(() =>
  props.canEdit
    ? groups.value
        .filter((ids) => ids.every((id) => props.nodes.get(id)?.locked === false))
        .map((ids) => ({
          key: ids.join("|"),
          ids,
          box: unionBounds(ids.flatMap((id) => props.nodes.get(id) ?? [])),
        }))
    : []
);

// Khung vô hình để Transformer bám vào; các phần thật được tính lại khi thả chuột.
const proxyConfig = ({ left, top, width, height }: BoxBounds) => ({
  x: left,
  y: top,
  width,
  height,
  rotation: 0,
  scaleX: 1,
  scaleY: 1,
  listening: false,
});

/** Khi chọn >= 2 đối tượng (khối rời hoặc nhiều nhóm) không khóa: hiện khung chung để resize và xoay cả cụm. */
const multiTransformGroup = computed<ResizedGroup | null>(() => {
  if (!props.canEdit) return null;
  const groupMemberIds = new Set(resizableGroups.value.flatMap((group) => group.ids));
  const standaloneIds = visibleIds.value.filter((id) => !groupMemberIds.has(id));
  if (standaloneIds.length + resizableGroups.value.length < 2) return null;
  const allIds = [...standaloneIds, ...groupMemberIds];
  const nodes = allIds.flatMap((id) => props.nodes.get(id) ?? []);
  if (nodes.length < 2) return null;
  return {
    key: `multi:${allIds.join("|")}`,
    ids: allIds,
    box: unionBounds(nodes),
  };
});

const multiProxyRef = ref<VueKonvaRef<Konva.Rect> | null>(null);
const multiTransformerRef = ref<VueKonvaRef<Konva.Transformer> | null>(null);

const proxies = new Map<string, VueKonvaRef<Konva.Rect>>();
const groupTransformers = new Map<string, VueKonvaRef<Konva.Transformer>>();
function setProxy(key: string, el: unknown) {
  if (el) proxies.set(key, el as VueKonvaRef<Konva.Rect>);
  else proxies.delete(key);
}
function setGroupTransformer(key: string, el: unknown) {
  if (el) groupTransformers.set(key, el as VueKonvaRef<Konva.Transformer>);
  else groupTransformers.delete(key);
}

type ResizedGroup = { key: string; ids: string[]; box: BoxBounds };

/** Khung đang được kéo tới đâu. */
function proxyBounds(proxy: Konva.Rect, box: BoxBounds): BoxBounds {
  const width = box.width * proxy.scaleX();
  const height = box.height * proxy.scaleY();
  const left = proxy.x();
  const top = proxy.y();
  return { left, top, width, height, right: left + width, bottom: top + height };
}

function boxCenter(box: BoxBounds): { x: number; y: number } {
  return { x: box.left + box.width / 2, y: box.top + box.height / 2 };
}

type RotateGuide = {
  cx: number;
  cy: number;
  halfSpanX: number;
  halfSpanY: number;
};

const ROTATE_GUIDE_EXTEND_PX = 36;
const ROTATE_GUIDE_DASH_PX = 4;
const rotatingGuide = ref<RotateGuide | null>(null);
const liveTextBoxes = new Map<string, LiveBox>();

function setRotateGuideFromBox(box: BoxBounds) {
  const extend = ROTATE_GUIDE_EXTEND_PX / props.getScale();
  const half = Math.max(box.width, box.height) / 2 + extend;
  rotatingGuide.value = {
    cx: box.left + box.width / 2,
    cy: box.top + box.height / 2,
    halfSpanX: half,
    halfSpanY: half,
  };
}

function onNodeTransform(id: string) {
  const tr = transformers.get(id)?.getNode();
  const node = props.resolveNode(id);
  const data = props.nodes.get(id);
  if (!tr || !node || !data) {
    if (rotatingGuide.value) rotatingGuide.value = null;
    return;
  }
  const anchor = tr.getActiveAnchor();
  const hasScaledText = isEntity(data) || (data.kind !== "text" && canScaleNodeFont(data));
  if (anchor && anchor !== "rotater" && hasScaledText && !isGrouped(id)) {
    previewScaledText(id, data, node, tr);
    return;
  }
  // Kéo thanh dọc trái/phải của khung chữ: cập nhật width + xuống dòng trực tiếp 60fps, không kéo méo chữ.
  if (isResponsiveTextNode(data) && (anchor === "middle-left" || anchor === "middle-right")) {
    if (rotatingGuide.value) rotatingGuide.value = null;
    const prevWidth = liveTextBoxes.get(id)?.width ?? data.width;
    const nextWidth = Math.min(
      MAX_NODE_SIZE,
      Math.max(MIN_NODE_SIZE, Math.round(prevWidth * Math.abs(node.scaleX())))
    );
    const nextHeight = measureWrappedTextHeight(data.text ?? "", nextWidth, data.style);
    const liveBox = { x: node.x(), y: node.y(), width: nextWidth, height: nextHeight };
    liveTextBoxes.set(id, liveBox);
    node.scale({ x: 1, y: 1 });
    const group = node as Konva.Group;
    const box = group.findOne<Konva.Rect>("Rect");
    const textField = group.findOne<Konva.Text>(`.${TEXT_FIELD_NAME}`);
    box?.setAttrs({ width: nextWidth, height: nextHeight });
    textField?.setAttrs({ width: nextWidth, height: nextHeight });
    tr.forceUpdate();
    emit("text-preview", id, liveBox);
    return;
  }
  if (anchor !== "rotater") {
    if (rotatingGuide.value) rotatingGuide.value = null;
    return;
  }
  const rad = (node.rotation() * Math.PI) / 180;
  const cos = Math.cos(rad);
  const sin = Math.sin(rad);
  const w = data.width * node.scaleX();
  const h = data.height * node.scaleY();
  const cx = node.x() + (w / 2) * cos - (h / 2) * sin;
  const cy = node.y() + (w / 2) * sin + (h / 2) * cos;
  const extend = ROTATE_GUIDE_EXTEND_PX / props.getScale();
  const half = Math.max(w, h) / 2 + extend;
  rotatingGuide.value = {
    cx,
    cy,
    halfSpanX: half,
    halfSpanY: half,
  };
}

function previewScaledText(id: string, data: ShapeNode, node: Konva.Node, tr: Konva.Transformer) {
  const previous = liveTextBoxes.get(id) ?? data;
  const width = Math.round(previous.width * Math.abs(node.scaleX()));
  const height = Math.round(previous.height * Math.abs(node.scaleY()));
  const next = resizeWithText(data, clampSize(width), clampSize(height));
  const liveBox = { x: node.x(), y: node.y(), ...next };
  liveTextBoxes.set(id, liveBox);
  node.scale({ x: 1, y: 1 });
  (node as Konva.Group)
    .findOne<Konva.Rect>("Rect")
    ?.setAttrs({ width: next.width, height: next.height });
  emit("text-preview", id, liveBox);
  void nextTick(() => tr.forceUpdate());
}

const clampSize = (size: number) => Math.min(MAX_NODE_SIZE, Math.max(MIN_NODE_SIZE, size));

function onNodeTransformEnd(id: string) {
  rotatingGuide.value = null;
  const liveBox = liveTextBoxes.get(id);
  liveTextBoxes.delete(id);
  emit("transformend", id, liveBox);
}

function onGroupTransform({ key, ids, box }: ResizedGroup) {
  const proxy = proxies.get(key)?.getNode();
  if (!proxy) return;
  const tr = groupTransformers.get(key)?.getNode();
  const rot = proxy.rotation();
  if (tr?.getActiveAnchor()?.startsWith("rotater") || Math.abs(rot) > 0.01) {
    setRotateGuideFromBox(box);
    emit("group-rotate-preview", ids, boxCenter(box), rot);
    return;
  }
  if (rotatingGuide.value) rotatingGuide.value = null;
  emit("group-preview", ids, box, proxyBounds(proxy, box));
}

function onGroupTransformEnd({ key, ids, box }: ResizedGroup) {
  rotatingGuide.value = null;
  const proxy = proxies.get(key)?.getNode();
  if (!proxy) return;
  const rot = proxy.rotation();
  const to = proxyBounds(proxy, box);
  // Trả khung về dữ liệu cũ; lưu được thì dữ liệu mới sẽ đẩy nó sang chỗ mới.
  proxy.setAttrs(proxyConfig(box));
  if (Math.abs(rot) > 0.01) {
    emit("group-rotate", ids, boxCenter(box), rot);
    return;
  }
  emit("group-resize", ids, box, to);
}

function onMultiTransform() {
  const group = multiTransformGroup.value;
  const proxy = multiProxyRef.value?.getNode();
  if (!group || !proxy) return;
  const tr = multiTransformerRef.value?.getNode();
  const rot = proxy.rotation();
  if (tr?.getActiveAnchor()?.startsWith("rotater") || Math.abs(rot) > 0.01) {
    setRotateGuideFromBox(group.box);
    emit("group-rotate-preview", group.ids, boxCenter(group.box), rot);
  } else {
    if (rotatingGuide.value) rotatingGuide.value = null;
    emit("group-preview", group.ids, group.box, proxyBounds(proxy, group.box));
  }
  void nextTick(() => {
    for (const tr of transformers.values()) tr.getNode().forceUpdate();
    for (const tr of groupTransformers.values()) tr.getNode().forceUpdate();
    layerRef.value?.getNode().batchDraw();
  });
}

function onMultiTransformEnd() {
  rotatingGuide.value = null;
  const group = multiTransformGroup.value;
  const proxy = multiProxyRef.value?.getNode();
  if (!group || !proxy) return;
  const rot = proxy.rotation();
  const to = proxyBounds(proxy, group.box);
  proxy.setAttrs(proxyConfig(group.box));
  if (Math.abs(rot) > 0.01) {
    emit("group-rotate", group.ids, boxCenter(group.box), rot);
    return;
  }
  emit("group-resize", group.ids, group.box, to);
}

const groupConfig = computed(() => ({
  listening: false,
  stroke: CANVAS_COLORS.accent,
  strokeWidth: SELECTION_STROKE_WIDTH,
  strokeScaleEnabled: false,
  // Đọc vị trí từ node Konva lúc vẽ để khung đi theo khi đang kéo.
  sceneFunc(ctx: Context, shape: Shape) {
    ctx.beginPath();
    const framed = new Set(resizableGroups.value.map((group) => group.ids[0]));
    for (const ids of groups.value) {
      if (framed.has(ids[0])) continue; // đã có khung của Transformer
      const rects = ids.flatMap((id) => {
        const node = props.resolveNode(id);
        return node ? [visibleRect(node)] : [];
      });
      if (rects.length === 0) continue;
      const x = Math.min(...rects.map((r) => r.x));
      const y = Math.min(...rects.map((r) => r.y));
      const right = Math.max(...rects.map((r) => r.x + r.width));
      const bottom = Math.max(...rects.map((r) => r.y + r.height));
      ctx.rect(x, y, right - x, bottom - y);
    }
    ctx.strokeShape(shape);
  },
}));

const layerRef = ref<VueKonvaRef<Konva.Layer> | null>(null);
/**
 * Khung đổi cỡ đi theo các phần đang được kéo, vị trí đọc từ node Konva chứ chưa có trong dữ liệu.
 * Không kéo thì khung lấy đúng theo dữ liệu: node có thể còn đang lướt dở tới chỗ mới.
 */
function followFrames(dragging: boolean) {
  for (const { key, ids, box } of resizableGroups.value) {
    const proxy = proxies.get(key)?.getNode();
    const data = props.nodes.get(ids[0]);
    const node = props.resolveNode(ids[0]);
    if (!proxy || !data || !node) continue;
    const dx = dragging ? node.x() - data.x : 0;
    const dy = dragging ? node.y() - data.y : 0;
    proxy.position({ x: box.left + dx, y: box.top + dy });
    groupTransformers.get(key)?.getNode().forceUpdate();
  }
  const multi = multiTransformGroup.value;
  const multiProxy = multiProxyRef.value?.getNode();
  if (multi && multiProxy) {
    const data = props.nodes.get(multi.ids[0]);
    const node = props.resolveNode(multi.ids[0]);
    if (data && node) {
      const dx = dragging ? node.x() - data.x : 0;
      const dy = dragging ? node.y() - data.y : 0;
      multiProxy.position({ x: multi.box.left + dx, y: multi.box.top + dy });
      multiTransformerRef.value?.getNode().forceUpdate();
    }
  }
}
const redraw = (dragging = false) => {
  followFrames(dragging);
  layerRef.value?.getNode().batchDraw();
};
defineExpose({ redraw });
watch(
  () => props.nodes,
  () => void nextTick(() => redraw())
);

let attachRun = 0;
async function attach() {
  const run = ++attachRun;
  await nextTick();
  if (run !== attachRun) return; // đã có lần attach mới hơn, bỏ lần cũ
  // Chỉ gắn cho Transformer còn hợp lệ theo danh sách chọn hiện hành sau khi Vue đã patch xong.
  const valid = new Set(visibleIds.value);
  for (const [id, tr] of transformers) {
    if (!valid.has(id)) continue;
    const node = props.resolveNode(id);
    tr.getNode().nodes(node ? [node] : []);
  }
  for (const [key, tr] of groupTransformers) {
    const proxy = proxies.get(key)?.getNode();
    if (!proxy) continue;
    tr.getNode().nodes([proxy]);
  }
  const multiTr = multiTransformerRef.value?.getNode();
  const multiProxy = multiProxyRef.value?.getNode();
  if (multiTr && multiProxy) {
    multiTr.nodes([multiProxy]);
  }
  redraw();
}
watch(
  () => props.ids,
  () => {
    rotatingGuide.value = null;
    if (liveTextBoxes.size > 0) {
      for (const id of liveTextBoxes.keys()) {
        const node = props.resolveNode(id);
        const data = props.nodes.get(id);
        if (!node) continue;
        node.scale({ x: 1, y: 1 });
        if (data) {
          node.position({ x: data.x, y: data.y });
          const group = node as Konva.Group;
          const box = group.findOne<Konva.Rect>("Rect");
          const textField = group.findOne<Konva.Text>(`.${TEXT_FIELD_NAME}`);
          box?.setAttrs({ width: data.width, height: data.height });
          textField?.setAttrs({ width: data.width, height: data.height });
        }
        node.getLayer()?.batchDraw();
      }
      liveTextBoxes.clear();
    }
  }
);
watch([() => props.ids, () => props.nodes, () => props.canEdit], attach);

const isGrouped = (id: string) => groups.value.some((ids) => ids.includes(id));

/** Thêm snapping trước các ràng buộc cỡ sẵn có (bỏ qua khi đang xoay bằng nút rotater). */
function withSnap(
  ids: string[],
  base: typeof config.value,
  getTransformer?: () => Konva.Transformer | undefined
) {
  return {
    ...base,
    boundBoxFunc: (oldBox: ScreenBox, newBox: ScreenBox) => {
      if (getTransformer?.()?.getActiveAnchor()?.startsWith("rotater")) return newBox;
      return base.boundBoxFunc(oldBox, props.snapResize(ids, oldBox, newBox));
    },
  };
}

const ROTATE_ANCHOR_SIZE = 22;
const ROTATE_ANCHOR_OFFSET = 28;
const ROTATE_ANCHOR_BORDER = "#A1A1AA";
const ROTATE_ANCHOR_ICON = "#18181B";
const ROTATION_SNAPS = [0, 45, 90, 135, 180, 225, 270, 315];
const ROTATION_SNAP_TOLERANCE = 3;

function styleRotateAnchor(anchor: Konva.Rect) {
  if (!anchor.hasName("rotater")) return;
  const r = ROTATE_ANCHOR_SIZE / 2;
  anchor.width(ROTATE_ANCHOR_SIZE);
  anchor.height(ROTATE_ANCHOR_SIZE);
  anchor.offsetX(r);
  anchor.offsetY(r);
  anchor.cornerRadius(r);
  anchor.fill("#FFFFFF");
  anchor.stroke(ROTATE_ANCHOR_BORDER);
  anchor.strokeWidth(1.25);
  anchor.sceneFunc((ctx, shape) => {
    const cx = r;
    const cy = r;

    // Nền tròn trắng + viền xám mảnh (gọi fillStrokeShape để Konva vẽ cả hit canvas nhận chuột)
    ctx.beginPath();
    ctx.arc(cx, cy, r - 0.75, 0, Math.PI * 2);
    ctx.fillStrokeShape(shape);

    // 2 mũi tên vòng cung đối xứng kiểu xoay/refresh
    const arcR = 4.6;
    ctx.strokeStyle = ROTATE_ANCHOR_ICON;
    ctx.lineWidth = 1.45;
    ctx.lineCap = "round";
    ctx.lineJoin = "round";

    // Cung phải (xoay xuống theo chiều kim đồng hồ) + đầu mũi tên dưới-phải
    ctx.beginPath();
    ctx.arc(cx, cy, arcR, -Math.PI * 0.36, Math.PI * 0.36, false);
    const rx = cx + Math.cos(Math.PI * 0.36) * arcR;
    const ry = cy + Math.sin(Math.PI * 0.36) * arcR;
    ctx.moveTo(rx - 0.3, ry - 2.9);
    ctx.lineTo(rx - 0.3, ry + 0.1);
    ctx.lineTo(rx + 2.7, ry + 0.1);
    ctx.stroke();

    // Cung trái (xoay lên theo chiều kim đồng hồ) + đầu mũi tên trên-trái
    ctx.beginPath();
    ctx.arc(cx, cy, arcR, Math.PI * 0.64, Math.PI * 1.36, false);
    const lx = cx + Math.cos(Math.PI * 1.36) * arcR;
    const ly = cy + Math.sin(Math.PI * 1.36) * arcR;
    ctx.moveTo(lx + 0.3, ly + 2.9);
    ctx.lineTo(lx + 0.3, ly - 0.1);
    ctx.lineTo(lx - 2.7, ly - 0.1);
    ctx.stroke();
  });
}

const TEXT_SIDE_PILL_WIDTH = 5;
const TEXT_SIDE_PILL_HEIGHT = 16;

function styleTextAnchor(anchor: Konva.Rect) {
  if (anchor.hasName("rotater")) {
    styleRotateAnchor(anchor);
    return;
  }
  if (anchor.hasName("middle-left") || anchor.hasName("middle-right")) {
    anchor.width(TEXT_SIDE_PILL_WIDTH);
    anchor.height(TEXT_SIDE_PILL_HEIGHT);
    anchor.offsetX(TEXT_SIDE_PILL_WIDTH / 2);
    anchor.offsetY(TEXT_SIDE_PILL_HEIGHT / 2);
    anchor.cornerRadius(TEXT_SIDE_PILL_WIDTH / 2);
    anchor.fill("#FFFFFF");
    anchor.stroke(CANVAS_COLORS.accent);
    anchor.strokeWidth(1.25);
  }
}

const config = computed(() => ({
  rotateEnabled: props.canEdit && ROTATE_ENABLED && !multiTransformGroup.value,
  rotateAnchorOffset: ROTATE_ANCHOR_OFFSET,
  rotationSnaps: ROTATION_SNAPS,
  rotationSnapTolerance: ROTATION_SNAP_TOLERANCE,
  keepRatio: false,
  flipEnabled: false,
  ignoreStroke: true,
  anchorSize: 9,
  anchorCornerRadius: 4.5,
  resizeEnabled: props.canEdit && !multiTransformGroup.value,
  borderStroke: CANVAS_COLORS.accent,
  borderStrokeWidth: SELECTION_STROKE_WIDTH,
  anchorStroke: CANVAS_COLORS.accent,
  anchorStyleFunc: styleRotateAnchor,
  boundBoxFunc(
    oldBox: { width: number; height: number },
    newBox: { width: number; height: number }
  ) {
    const scale = props.getScale();
    const min = MIN_NODE_SIZE * scale;
    const max = MAX_NODE_SIZE * scale;
    const outOfRange =
      (newBox.width < min && newBox.width < oldBox.width) ||
      (newBox.height < min && newBox.height < oldBox.height) ||
      (newBox.width > max && newBox.width > oldBox.width) ||
      (newBox.height > max && newBox.height > oldBox.height);
    return outOfRange ? (oldBox as typeof newBox) : newBox;
  },
}));

const multiTransformConfig = computed(() => {
  const group = multiTransformGroup.value;
  const base = {
    ...config.value,
    rotateEnabled: props.canEdit && ROTATE_ENABLED,
    resizeEnabled: props.canEdit,
    borderEnabled: false,
  };
  return group ? withSnap(group.ids, base, () => multiTransformerRef.value?.getNode()) : base;
});

type TransformBox = { x: number; y: number; width: number; height: number; rotation: number };

/** Frame đổi cỡ thì dừng ở mép frame bên cạnh. Hộp của Transformer tính theo màn hình. */
function stopAtFrames(id: string, oldBox: TransformBox, newBox: TransformBox): TransformBox {
  const view = layerRef.value?.getNode().getAbsoluteTransform();
  if (!view || newBox.rotation !== 0) return newBox;
  const toWorld = view.copy().invert();
  const boundsOf = ({ x, y, width, height }: TransformBox) => {
    const start = toWorld.point({ x, y });
    const end = toWorld.point({ x: x + width, y: y + height });
    return { left: start.x, top: start.y, right: end.x, bottom: end.y };
  };
  const others = [...props.nodes.values()]
    .filter((node) => isExclusiveFrame(node) && node.id !== id)
    .map(nodeBounds);
  const to = boundsOf(newBox);
  const stopped = clampResize(boundsOf(oldBox), to, others);
  if (stopped === to) return newBox;
  const start = view.point({ x: stopped.left, y: stopped.top });
  const end = view.point({ x: stopped.right, y: stopped.bottom });
  return { ...newBox, ...start, width: end.x - start.x, height: end.y - start.y };
}

/** Đường kẻ chỉ kéo dài theo chiều của nó, không kéo dày thành khối đặc. */
function configFor(id: string) {
  const node = props.nodes.get(id);
  const isUnlocked = node && freedomOf(node);
  if (node?.locked) return { ...config.value, resizeEnabled: false, rotateEnabled: false };
  if (isGrouped(id) && !isUnlocked) {
    return { ...config.value, resizeEnabled: false, rotateEnabled: false };
  }
  if (node && isExclusiveFrame(node)) {
    const { boundBoxFunc } = config.value;
    return {
      ...config.value,
      boundBoxFunc: (oldBox: TransformBox, newBox: TransformBox) =>
        stopAtFrames(id, oldBox, boundBoxFunc(oldBox, newBox) as TransformBox),
    };
  }
  // Thực thể: 4 góc phóng cỡ chữ, 2 cạnh bên đổi bề ngang; chiều cao theo số thuộc tính.
  if (node && isEntity(node)) {
    return {
      ...withSnap([id], config.value, () => transformers.get(id)?.getNode()),
      keepRatio: true,
      enabledAnchors: [
        "top-left",
        "top-right",
        "bottom-left",
        "bottom-right",
        "middle-left",
        "middle-right",
      ],
    };
  }
  // Khối chữ đơn lẻ (kiểu Canva): 4 góc phóng to/thu nhỏ cỡ chữ, 2 thanh dọc hai bên chỉnh chiều ngang không đổi cỡ chữ.
  if (isResponsiveTextNode(node)) {
    return {
      ...withSnap([id], config.value, () => transformers.get(id)?.getNode()),
      keepRatio: true,
      anchorStyleFunc: styleTextAnchor,
      enabledAnchors: [
        "top-left",
        "top-right",
        "bottom-left",
        "bottom-right",
        "middle-left",
        "middle-right",
      ],
    };
  }
  // Icon đơn lẻ giữ tỉ lệ khi kéo 4 góc để không bị méo khung.
  if (node?.kind === "text" && node.style.fontFamily === ICON_FONT_FAMILY) {
    return {
      ...withSnap([id], config.value, () => transformers.get(id)?.getNode()),
      keepRatio: true,
      enabledAnchors: ["top-left", "top-right", "bottom-left", "bottom-right"],
    };
  }
  // Khối đã có ảnh giữ tỉ lệ: kéo lệch sẽ cắt mất một phần ảnh.
  if (node?.kind === "image" && node.assetRef) {
    return {
      ...config.value,
      keepRatio: true,
      enabledAnchors: ["top-left", "top-right", "bottom-left", "bottom-right"],
    };
  }
  // Hình tròn giữ tỉ lệ khi đổi cỡ, để không thành hình elip.
  if (node && isEllipseShape(node) && Math.abs(node.width - node.height) < 1) {
    return {
      ...withSnap([id], config.value, () => transformers.get(id)?.getNode()),
      keepRatio: true,
      enabledAnchors: ["top-left", "top-right", "bottom-left", "bottom-right"],
    };
  }
  if (!node || node.kind !== "rect") {
    return withSnap([id], config.value, () => transformers.get(id)?.getNode());
  }
  if (node.height <= MAX_LINE_THICKNESS) {
    return { ...config.value, enabledAnchors: ["middle-left", "middle-right"] };
  }
  if (node.width <= MAX_LINE_THICKNESS) {
    return { ...config.value, enabledAnchors: ["top-center", "bottom-center"] };
  }
  return withSnap([id], config.value, () => transformers.get(id)?.getNode());
}

const HANDLE_RADIUS = 6;
const ADD_HANDLE_RADIUS = 4;
const handleConfigs = computed(() =>
  props.handles.map((handle) => ({
    handle,
    config: {
      name: CONNECTOR_HANDLE_NAME,
      x: handle.x,
      y: handle.y,
      radius: (handle.kind === "add" ? ADD_HANDLE_RADIUS : HANDLE_RADIUS) / props.getScale(),
      opacity: handle.kind === "add" ? 0.6 : 1,
      hitStrokeWidth: (HANDLE_RADIUS * 2) / props.getScale(),
      fill: handle.attached ? CANVAS_COLORS.accent : "#FFFFFF",
      stroke: CANVAS_COLORS.accent,
      strokeWidth: SELECTION_STROKE_WIDTH,
      strokeScaleEnabled: false,
      draggable: props.canEdit,
    },
  }))
);
/** Nhấp đúp: xóa điểm gấp, hoặc trả đoạn giữa về chính giữa. */
function onHandleDoubleClick(e: Konva.KonvaEventObject<MouseEvent>, id: string, side: HandleKey) {
  e.cancelBubble = true;
  if (props.canEdit && (side === "bend" || side.startsWith("via:"))) emit("via-remove", id, side);
}

function onHandleDragMove(e: Konva.KonvaEventObject<DragEvent>, id: string, side: HandleKey) {
  const circle = e.target;
  emit("endpoint-move", id, side);
  // Chốt đoạn giữa không chạy theo chuột: luôn nằm chính giữa đoạn, đoạn trượt tới đâu theo tới đó.
  if (side !== "bend") return;
  void nextTick(() => {
    const handle = props.handles.find((item) => item.id === id && item.side === side);
    if (handle) circle.position({ x: handle.x, y: handle.y });
  });
}

function onHandleDragEnd(e: Konva.KonvaEventObject<DragEvent>, id: string, side: HandleKey) {
  const circle = e.target;
  emit("endpoint-drop");
  // Konva để chốt ở chỗ thả chuột: đưa về đúng đầu dây (mép khối vừa nối).
  void nextTick(() => {
    const handle = props.handles.find((item) => item.id === id && item.side === side);
    if (handle) circle.position({ x: handle.x, y: handle.y });
  });
}

// Điểm bắt dây hiển thị kiểu draw.io: dấu × xanh lơ, điểm sắp bắt có thêm vầng tròn.
const PORT_COLOR = "#29B6F2";
const PORT_CROSS = "M-3 -3L3 3M3 -3L-3 3";
const PORT_HALO_RADIUS = 8;
const portConfigs = computed(() =>
  props.snapPorts.map(({ x, y }) => ({
    x,
    y,
    data: PORT_CROSS,
    scaleX: 1 / props.getScale(),
    scaleY: 1 / props.getScale(),
    stroke: PORT_COLOR,
    strokeWidth: 1.5,
    strokeScaleEnabled: false,
    listening: false,
  }))
);
const activePortConfig = computed(() => {
  const port = props.snapPorts.find((item) => item.active);
  if (!port) return null;
  return {
    x: port.x,
    y: port.y,
    radius: PORT_HALO_RADIUS / props.getScale(),
    fill: PORT_COLOR,
    opacity: 0.4,
    listening: false,
  };
});

const snapConfig = computed(() => {
  const bounds = props.snapBounds;
  if (!bounds) return null;
  return {
    x: bounds.left,
    y: bounds.top,
    width: bounds.right - bounds.left,
    height: bounds.bottom - bounds.top,
    fill: CANVAS_COLORS.accentFill,
    stroke: CANVAS_COLORS.accent,
    strokeWidth: SELECTION_STROKE_WIDTH,
    strokeScaleEnabled: false,
    listening: false,
  };
});

const rotateGuideShapes = computed(() => {
  const g = rotatingGuide.value;
  if (!g) return null;
  const px = 1 / props.getScale();
  const lineBase = {
    stroke: CANVAS_COLORS.accent,
    strokeWidth: px,
    dash: [ROTATE_GUIDE_DASH_PX * px, ROTATE_GUIDE_DASH_PX * px],
    listening: false,
    perfectDrawEnabled: false,
  };
  return {
    vertical: { ...lineBase, points: [g.cx, g.cy - g.halfSpanY, g.cx, g.cy + g.halfSpanY] },
    horizontal: { ...lineBase, points: [g.cx - g.halfSpanX, g.cy, g.cx + g.halfSpanX, g.cy] },
    centerDot: {
      x: g.cx,
      y: g.cy,
      radius: 3 * px,
      fill: "#FFFFFF",
      stroke: CANVAS_COLORS.accent,
      strokeWidth: 1.5 * px,
      listening: false,
      perfectDrawEnabled: false,
    },
  };
});

const marqueeConfig = computed(() => ({
  ...props.marquee,
  fill: CANVAS_COLORS.accentFill,
  stroke: CANVAS_COLORS.accent,
  strokeWidth: 1,
  strokeScaleEnabled: false,
  listening: false,
}));
</script>

<template>
  <v-layer ref="layerRef">
    <v-shape v-if="groups.length > 0" :config="groupConfig" />
    <template v-for="group in resizableGroups" :key="group.key">
      <v-rect :ref="(el: unknown) => setProxy(group.key, el)" :config="proxyConfig(group.box)" />
      <v-transformer
        :ref="(el: unknown) => setGroupTransformer(group.key, el)"
        :config="withSnap(group.ids, config, () => groupTransformers.get(group.key)?.getNode())"
        @transform="onGroupTransform(group)"
        @transformend="onGroupTransformEnd(group)"
      />
    </template>
    <v-transformer
      v-for="id in visibleIds"
      :key="id"
      :ref="(el: unknown) => setRef(id, el)"
      :config="configFor(id)"
      @transform="onNodeTransform(id)"
      @transformend="onNodeTransformEnd(id)"
    />
    <template v-if="multiTransformGroup">
      <v-rect
        ref="multiProxyRef"
        :key="multiTransformGroup.key"
        :config="proxyConfig(multiTransformGroup.box)"
      />
      <v-transformer
        ref="multiTransformerRef"
        :key="`tr:${multiTransformGroup.key}`"
        :config="multiTransformConfig"
        @transform="onMultiTransform"
        @transformend="onMultiTransformEnd"
      />
    </template>
    <v-group v-if="rotateGuideShapes" :config="{ listening: false }">
      <v-line :config="rotateGuideShapes.vertical" />
      <v-line :config="rotateGuideShapes.horizontal" />
      <v-circle :config="rotateGuideShapes.centerDot" />
    </v-group>
    <!-- Đã hiện điểm bắt thì không phủ màu lên khối, giống draw.io. -->
    <v-rect v-if="snapConfig && snapPorts.length === 0" :config="snapConfig" />
    <v-circle v-if="activePortConfig" :config="activePortConfig" />
    <v-path v-for="(item, index) in portConfigs" :key="`port-${index}`" :config="item" />
    <v-circle
      v-for="item in handleConfigs"
      :key="`${item.handle.id}-${item.handle.side}`"
      :config="item.config"
      @dragmove="onHandleDragMove($event, item.handle.id, item.handle.side)"
      @dragend="onHandleDragEnd($event, item.handle.id, item.handle.side)"
      @dblclick="onHandleDoubleClick($event, item.handle.id, item.handle.side)"
    />
    <v-rect v-if="marquee" :config="marqueeConfig" />
  </v-layer>
</template>
