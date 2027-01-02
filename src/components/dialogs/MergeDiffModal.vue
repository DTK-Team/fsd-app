<script setup lang="ts">
import { entitySummary, isEntity } from "../../lib/canvas/entity";
import { computed, onBeforeUnmount, reactive, ref, watch } from "vue";
import {
  AlertTriangle,
  Check,
  ChevronDown,
  ChevronUp,
  Frame,
  Layers,
  Loader2,
  Maximize2,
  Move,
  Palette,
  SlidersHorizontal,
  Trash2,
  Type,
  X,
} from "lucide-vue-next";
import type { ConflictResolutionEntry, NodeConflict, ShapeNode } from "@fsd/contract";
import type { RoomPeerPresence } from "../../adapters/backendAdapter";
import { unionBounds } from "../../lib/canvas/frame";
import { buildHierarchy, unitOf, type Unit } from "../../lib/canvas/hierarchy";
import ConflictNodePreview from "./ConflictNodePreview.vue";

type ResolutionChoice = "keep_local" | "keep_remote";

interface PeerAvatar {
  peerId: string;
  name: string;
  tooltip: string;
  initials: string;
  color: string;
  isLocal: boolean;
}

interface FieldMeta {
  label: string;
  category: "style" | "text" | "layout" | "meta" | "delete";
  unit?: string;
  isColor?: boolean;
  isPercent?: boolean;
}

interface GroupPreview {
  localNode: ShapeNode | null;
  remoteNode: ShapeNode | null;
  mergedNode: ShapeNode | null;
  localNodes: ShapeNode[];
  remoteNodes: ShapeNode[];
  mergedNodes: ShapeNode[];
  localDeleted: boolean;
  remoteDeleted: boolean;
  mergedDeleted: boolean;
  scaleRefMinX: number;
  scaleRefMinY: number;
  scaleRefWidth: number;
  scaleRefHeight: number;
  showCoords: boolean;
}

interface ConflictGroup {
  key: string;
  nodeId: string;
  nodeName: string;
  tabId: string | null;
  tabLabel: string | null;
  isComposite: boolean;
  isFrameContainer: boolean;
  nodeIds: string[];
  conflicts: NodeConflict[];
  selectedLocalCount: number;
  selectedRemoteCount: number;
  preview: GroupPreview | null;
}

const NAME_SEPARATOR = " · ";
const MAX_COMPOSITE_SIBLINGS = 40;

const props = withDefaults(
  defineProps<{
    open: boolean;
    conflicts: readonly NodeConflict[];
    canEdit: boolean;
    resolving?: boolean;
    error?: string | null;
    tabLabels?: Record<string, string>;
    baseNodes?: Record<string, ShapeNode>;
    onlineEditors?: readonly RoomPeerPresence[];
  }>(),
  {
    resolving: false,
    error: null,
    tabLabels: () => ({}),
    baseNodes: () => ({}),
    onlineEditors: () => [],
  }
);

const PEER_COLORS = ["#047857", "#7c3aed", "#b45309", "#2563eb", "#db2777", "#0e7490"] as const;

function peerColor(peerId: string): string {
  if (peerId === "local") return "#18181b";
  let hash = 0;
  for (let i = 0; i < peerId.length; i += 1) {
    hash = (hash * 31 + peerId.charCodeAt(i)) >>> 0;
  }
  return PEER_COLORS[hash % PEER_COLORS.length];
}

function peerInitials(displayName: string, peerId: string): string {
  const source = (displayName.trim() || peerId.trim() || "?").replace(/[^a-zA-Z0-9\p{L}\s]/gu, "");
  const parts = source.split(/\s+/).filter(Boolean);
  if (parts.length >= 2) {
    return `${parts[0][0]}${parts[parts.length - 1][0]}`.toUpperCase();
  }
  return source.slice(0, 2).toUpperCase() || "?";
}

const onlineEditorAvatars = computed<PeerAvatar[]>(() => {
  const seen = new Set<string>();
  const list: PeerAvatar[] = [];
  for (const peer of props.onlineEditors) {
    if (!peer.peerId || seen.has(peer.peerId)) continue;
    seen.add(peer.peerId);
    const isLocal = peer.peerId === "local";
    const raw = peer.displayName?.trim() || (isLocal ? "Bạn" : peer.peerId);
    const name = isLocal && raw === "You" ? "Bạn" : raw;
    list.push({
      peerId: peer.peerId,
      name,
      tooltip: isLocal ? (name === "Bạn" ? "Bạn (đang online)" : `${name} (Bạn)`) : name,
      initials: peerInitials(name, peer.peerId),
      color: peerColor(peer.peerId),
      isLocal,
    });
  }
  return list.sort((a, b) => Number(b.isLocal) - Number(a.isLocal));
});

const visibleHeaderAvatars = computed(() => onlineEditorAvatars.value.slice(0, 4));
const hiddenHeaderAvatarCount = computed(() =>
  Math.max(0, onlineEditorAvatars.value.length - visibleHeaderAvatars.value.length)
);

const emit = defineEmits<{
  (e: "resolve", choices: ConflictResolutionEntry[]): void;
  (e: "auto-merge-all"): void;
}>();

const selections = reactive<Record<string, ResolutionChoice>>({});
const expandedGroups = reactive<Record<string, boolean>>({});

const FIELD_META: Record<string, FieldMeta> = {
  text: { label: "Nội dung văn bản", category: "text" },
  name: { label: "Tên khối", category: "meta" },
  x: { label: "Vị trí X", category: "layout", unit: "px" },
  y: { label: "Vị trí Y", category: "layout", unit: "px" },
  width: { label: "Chiều rộng", category: "layout", unit: "px" },
  height: { label: "Chiều cao", category: "layout", unit: "px" },
  rotation: { label: "Góc xoay", category: "layout", unit: "°" },
  zIndex: { label: "Thứ tự lớp", category: "layout" },
  locked: { label: "Khóa thao tác", category: "meta" },
  visible: { label: "Hiển thị", category: "meta" },
  groupId: { label: "Nhóm khối", category: "layout" },
  assetRef: { label: "Ảnh đính kèm", category: "meta" },
  kind: { label: "Loại khối", category: "meta" },
  "style.fill": { label: "Màu nền", category: "style", isColor: true },
  "style.stroke": { label: "Màu viền", category: "style", isColor: true },
  "style.color": { label: "Màu chữ", category: "style", isColor: true },
  "style.gradientColor": { label: "Màu chuyển sắc", category: "style", isColor: true },
  "style.textBgColor": { label: "Nền văn bản", category: "style", isColor: true },
  "style.textBorderColor": { label: "Viền văn bản", category: "style", isColor: true },
  "style.gradientEnabled": { label: "Chuyển sắc", category: "style" },
  "style.gradientDirection": { label: "Hướng chuyển sắc", category: "style" },
  "style.strokeStyle": { label: "Kiểu viền", category: "style" },
  "style.strokeWidth": { label: "Độ dày viền", category: "style", unit: "px" },
  "style.borderRadius": { label: "Bo góc", category: "style", unit: "px" },
  "style.shadow": { label: "Đổ bóng", category: "style" },
  "style.shadowDirection": { label: "Hướng bóng", category: "style" },
  "style.sketch": { label: "Nét vẽ tay", category: "style" },
  "style.fontFamily": { label: "Phông chữ", category: "text" },
  "style.fontSize": { label: "Cỡ chữ", category: "text", unit: "px" },
  "style.fontBold": { label: "Chữ đậm", category: "text" },
  "style.fontItalic": { label: "Chữ nghiêng", category: "text" },
  "style.textUnderline": { label: "Gạch chân", category: "text" },
  "style.textStrikethrough": { label: "Gạch ngang", category: "text" },
  "style.textAlign": { label: "Căn lề ngang", category: "text" },
  "style.verticalAlign": { label: "Căn lề dọc", category: "text" },
  "style.wordWrap": { label: "Tự xuống dòng", category: "text" },
  "style.flipH": { label: "Lật ngang", category: "style" },
  "style.flipV": { label: "Lật dọc", category: "style" },
  "style.opacity": { label: "Độ mờ đục", category: "style", isPercent: true },
};

const ENUM_LABELS: Record<string, string> = {
  solid: "Nét liền",
  dashed: "Nét đứt",
  dotted: "Nét chấm",
  left: "Trái",
  center: "Giữa",
  right: "Phải",
  top: "Trên",
  middle: "Giữa",
  bottom: "Dưới",
  south: "Trên xuống dưới",
  north: "Dưới lên trên",
  east: "Trái sang phải",
  west: "Phải sang trái",
  "bottom-right": "Dưới phải",
  "bottom-left": "Dưới trái",
  "top-right": "Trên phải",
  "top-left": "Trên trái",
  frame: "Khung",
  rect: "Hình chữ nhật",
  text: "Văn bản",
  button: "Nút bấm",
  input: "Ô nhập liệu",
  image: "Hình ảnh",
  navbar: "Thanh điều hướng",
  ellipse: "Hình elip",
  triangle: "Tam giác",
  diamond: "Hình thoi",
  hexagon: "Lục giác",
  star: "Ngôi sao",
  note: "Ghi chú",
};

const HEX_COLOR_RE = /^#(?:[0-9a-f]{3}|[0-9a-f]{4}|[0-9a-f]{6}|[0-9a-f]{8})$/i;

watch(
  () => props.conflicts,
  (list) => {
    const activeIds = new Set(list.map((c) => c.id));
    for (const key of Object.keys(selections)) {
      if (!activeIds.has(key)) {
        delete selections[key];
      }
    }
    for (const conflict of list) {
      if (!selections[conflict.id]) {
        selections[conflict.id] = "keep_local";
      }
    }
  },
  { immediate: true, deep: true }
);

function getFieldMeta(conflict: NodeConflict): FieldMeta {
  if (conflict.kind !== "field_modified" || conflict.field === "*") {
    return {
      label: conflict.kind === "edit_vs_delete" ? "Bản sửa / Đã xóa" : "Đã xóa / Bản sửa",
      category: "delete",
    };
  }
  return (
    FIELD_META[conflict.field] ?? {
      label: conflict.field.replace(/^style\./, ""),
      category: "meta",
    }
  );
}

function getTabLabel(tabId?: string | null): string | null {
  if (!tabId) return null;
  const mapped = props.tabLabels?.[tabId]?.trim();
  if (mapped) return mapped;
  return tabId.length > 10 ? "Trang khác" : `Trang ${tabId}`;
}

function isColorValue(val: unknown, meta: FieldMeta): val is string {
  return typeof val === "string" && (Boolean(meta.isColor) || HEX_COLOR_RE.test(val.trim()));
}

function isShapeNode(val: unknown): val is ShapeNode {
  if (typeof val !== "object" || val === null || Array.isArray(val)) return false;
  const candidate = val as Partial<Record<keyof ShapeNode, unknown>>;
  return (
    typeof candidate.id === "string" &&
    typeof candidate.kind === "string" &&
    typeof candidate.x === "number" &&
    typeof candidate.y === "number" &&
    typeof candidate.width === "number" &&
    typeof candidate.height === "number" &&
    typeof candidate.rotation === "number" &&
    typeof candidate.zIndex === "number" &&
    typeof candidate.locked === "boolean" &&
    typeof candidate.visible === "boolean" &&
    typeof candidate.name === "string" &&
    typeof candidate.style === "object" &&
    candidate.style !== null &&
    !Array.isArray(candidate.style)
  );
}

function formatBooleanLabel(field: string, value: boolean): string {
  if (field === "visible") return value ? "Hiển thị" : "Đang ẩn";
  if (field === "locked") return value ? "Đã khóa" : "Mở khóa";
  return value ? "Bật" : "Tắt";
}

function formatScalarValue(conflict: NodeConflict, val: unknown): string {
  if (val === undefined || val === null) {
    return conflict.kind !== "field_modified" ? "Đã xóa khối" : "Trống / Mặc định";
  }
  if (typeof val === "boolean") {
    return formatBooleanLabel(conflict.field, val);
  }
  const meta = getFieldMeta(conflict);
  if (typeof val === "number") {
    if (meta.isPercent) return `${Math.round(val * 100)}%`;
    const rounded = Number.isInteger(val) ? String(val) : String(Math.round(val * 100) / 100);
    return meta.unit ? `${rounded} ${meta.unit}` : rounded;
  }
  if (typeof val === "string") {
    const trimmed = val.trim();
    if (!trimmed) return "Trống";
    if (meta.isColor || HEX_COLOR_RE.test(trimmed)) return trimmed.toUpperCase();
    return ENUM_LABELS[trimmed] ?? val;
  }
  return "Đã cập nhật";
}

function summarizeNodeObject(node: ShapeNode): {
  kindLabel: string;
  text: string | null;
  size: string | null;
  fill: string | null;
} {
  const kindLabel = ENUM_LABELS[node.kind] ?? (node.kind || "Khối");
  const text =
    node.kind !== "frame" && typeof node.text === "string" && node.text.trim()
      ? isEntity(node)
        ? entitySummary(node.text)
        : node.text.trim()
      : null;
  const size = `${Math.round(node.width)}×${Math.round(node.height)}px`;
  const rawFill = typeof node.style.fill === "string" ? node.style.fill.trim() : "";
  const fill = rawFill && HEX_COLOR_RE.test(rawFill) ? rawFill.toUpperCase() : null;
  return {
    kindLabel,
    text,
    size,
    fill,
  };
}

interface SideOption {
  choice: ResolutionChoice;
  label: string;
  value: unknown;
  isColor: boolean;
  isDeleteConflict: boolean;
  nodeSummary: ReturnType<typeof summarizeNodeObject> | null;
  formattedValue: string;
  isEmptyScalar: boolean;
}

function getSideOptions(conflict: NodeConflict): SideOption[] {
  const meta = getFieldMeta(conflict);
  const isDeleteConflict = conflict.kind !== "field_modified";
  const entries: Array<{ choice: ResolutionChoice; label: string; value: unknown }> = [
    { choice: "keep_local", label: "Bản của bạn", value: conflict.localValue },
    { choice: "keep_remote", label: "Bản từ nhóm", value: conflict.remoteValue },
  ];

  return entries.map(({ choice, label, value }) => {
    const color = isColorValue(value, meta);
    const nodeSummary = isDeleteConflict && isShapeNode(value) ? summarizeNodeObject(value) : null;
    return {
      choice,
      label,
      value,
      isColor: color,
      isDeleteConflict,
      nodeSummary,
      formattedValue: formatScalarValue(conflict, value),
      isEmptyScalar: value === null || value === undefined || value === "",
    };
  });
}

function isChoiceSelected(conflictId: string, choice: ResolutionChoice): boolean {
  const current = selections[conflictId] ?? "keep_local";
  return current === choice;
}

const UNSAFE_KEYS = new Set(["__proto__", "constructor", "prototype"]);
const LAYOUT_FIELDS = new Set(["x", "y", "width", "height", "rotation"]);

function cloneShapeNode(node: ShapeNode): ShapeNode {
  return { ...node, style: { ...node.style } };
}

function applyConflictPatch(node: ShapeNode, field: string, value: unknown): ShapeNode {
  const next = cloneShapeNode(node);
  if (field.startsWith("style.")) {
    const styleKey = field.slice("style.".length);
    if (!styleKey || UNSAFE_KEYS.has(styleKey)) return next;
    Reflect.set(next.style, styleKey, value);
    return next;
  }
  if (!field || field === "*" || UNSAFE_KEYS.has(field)) return next;
  Reflect.set(next, field, value);
  return next;
}

function resolveSideNode(
  conflicts: readonly NodeConflict[],
  baseNode: ShapeNode | null,
  pick: (conflict: NodeConflict) => "local" | "remote"
): { node: ShapeNode | null; deleted: boolean } {
  let current: ShapeNode | null = baseNode ? cloneShapeNode(baseNode) : null;
  let deleted = false;
  for (const conflict of conflicts) {
    const side = pick(conflict);
    const val = side === "local" ? conflict.localValue : conflict.remoteValue;
    if (conflict.kind !== "field_modified") {
      if (isShapeNode(val)) {
        current = cloneShapeNode(val);
        deleted = false;
      } else {
        current = null;
        deleted = true;
      }
      continue;
    }
    if (current) {
      current = applyConflictPatch(current, conflict.field, val);
    }
  }
  return { node: current, deleted };
}

function deriveComponentName(names: readonly string[]): string | null {
  const counts = new Map<string, number>();
  for (const name of names) {
    const [first, ...rest] = name.split(NAME_SEPARATOR);
    const trimmed = first?.trim();
    if (rest.length > 0 && trimmed) {
      counts.set(trimmed, (counts.get(trimmed) ?? 0) + 1);
    }
  }
  const [best] = [...counts.entries()].sort((a, b) => b[1] - a[1]);
  return best && best[1] > 1 ? best[0] : null;
}

function shortPartName(group: ConflictGroup, conflict: NodeConflict): string {
  const raw = conflict.nodeName?.trim() || conflict.nodeId;
  const prefix = `${group.nodeName}${NAME_SEPARATOR}`;
  if (raw.startsWith(prefix)) {
    const stripped = raw.slice(prefix.length).trim();
    if (stripped) return stripped;
  }
  return raw;
}

function buildCompositePreview(
  tabKey: string,
  nodeIds: readonly string[],
  siblingIds: readonly string[],
  conflictsByNodeId: Map<string, NodeConflict[]>,
  allConflicts: readonly NodeConflict[]
): GroupPreview | null {
  const localNodes: ShapeNode[] = [];
  const remoteNodes: ShapeNode[] = [];
  const mergedNodes: ShapeNode[] = [];
  const seen = new Set<string>();

  const uniqueIds = [...nodeIds, ...siblingIds].filter((id) => {
    if (seen.has(id)) return false;
    seen.add(id);
    return true;
  });

  for (const nodeId of uniqueIds) {
    const baseNode = props.baseNodes?.[`${tabKey}::${nodeId}`] ?? null;
    const nodeConflicts = conflictsByNodeId.get(nodeId) ?? [];
    if (nodeConflicts.length === 0) {
      if (baseNode) {
        const cloned = cloneShapeNode(baseNode);
        localNodes.push(cloned);
        remoteNodes.push(cloned);
        mergedNodes.push(cloned);
      }
      continue;
    }

    const localRes = resolveSideNode(nodeConflicts, baseNode, () => "local");
    const remoteRes = resolveSideNode(nodeConflicts, baseNode, () => "remote");
    const mergedRes = resolveSideNode(nodeConflicts, baseNode, (c) =>
      selections[c.id] === "keep_remote" ? "remote" : "local"
    );

    if (localRes.node && !localRes.deleted) localNodes.push(localRes.node);
    if (remoteRes.node && !remoteRes.deleted) remoteNodes.push(remoteRes.node);
    if (mergedRes.node && !mergedRes.deleted) mergedNodes.push(mergedRes.node);
  }

  const allCandidates = [...localNodes, ...remoteNodes, ...mergedNodes];
  if (allCandidates.length === 0) return null;

  const refBounds = unionBounds(allCandidates);
  const showCoords = allConflicts.some((c) => LAYOUT_FIELDS.has(c.field));

  return {
    localNode: localNodes.length === 1 ? localNodes[0] : null,
    remoteNode: remoteNodes.length === 1 ? remoteNodes[0] : null,
    mergedNode: mergedNodes.length === 1 ? mergedNodes[0] : null,
    localNodes,
    remoteNodes,
    mergedNodes,
    localDeleted: localNodes.length === 0,
    remoteDeleted: remoteNodes.length === 0,
    mergedDeleted: mergedNodes.length === 0,
    scaleRefMinX: refBounds.left,
    scaleRefMinY: refBounds.top,
    scaleRefWidth: refBounds.width,
    scaleRefHeight: refBounds.height,
    showCoords,
  };
}

function buildGroupPreview(
  group: {
    key: string;
    tabId: string | null;
    nodeIds: string[];
    isComposite: boolean;
    conflicts: NodeConflict[];
  },
  siblingIds: readonly string[]
): GroupPreview | null {
  const tabKey = group.tabId ?? "root";
  const byNode = new Map<string, NodeConflict[]>();
  for (const conflict of group.conflicts) {
    const bucket = byNode.get(conflict.nodeId);
    if (bucket) bucket.push(conflict);
    else byNode.set(conflict.nodeId, [conflict]);
  }
  if (group.isComposite) {
    return buildCompositePreview(tabKey, group.nodeIds, siblingIds, byNode, group.conflicts);
  }

  const baseNode = props.baseNodes?.[group.key] ?? null;
  const hasEmbeddedNode = group.conflicts.some(
    (c) => c.kind !== "field_modified" && (isShapeNode(c.localValue) || isShapeNode(c.remoteValue))
  );
  if (!baseNode && !hasEmbeddedNode) return null;

  const localRes = resolveSideNode(group.conflicts, baseNode, () => "local");
  const remoteRes = resolveSideNode(group.conflicts, baseNode, () => "remote");
  const mergedRes = resolveSideNode(group.conflicts, baseNode, (c) =>
    selections[c.id] === "keep_remote" ? "remote" : "local"
  );

  const candidates = [localRes.node, remoteRes.node, mergedRes.node].filter(
    (n): n is ShapeNode => n !== null
  );
  const refBounds = unionBounds(candidates);
  const showCoords = group.conflicts.some((c) => LAYOUT_FIELDS.has(c.field));

  return {
    localNode: localRes.node,
    remoteNode: remoteRes.node,
    mergedNode: mergedRes.node,
    localNodes: localRes.node ? [localRes.node] : [],
    remoteNodes: remoteRes.node ? [remoteRes.node] : [],
    mergedNodes: mergedRes.node ? [mergedRes.node] : [],
    localDeleted: localRes.deleted,
    remoteDeleted: remoteRes.deleted,
    mergedDeleted: mergedRes.deleted,
    scaleRefMinX: refBounds.left,
    scaleRefMinY: refBounds.top,
    scaleRefWidth: refBounds.width,
    scaleRefHeight: refBounds.height,
    showCoords,
  };
}

function collectDescendantNodeIds(root: Unit, out: string[], limit: number): void {
  const stack: Unit[] = [...root.children];
  while (stack.length > 0 && out.length < limit) {
    const next = stack.pop()!;
    for (const node of next.nodes) {
      out.push(node.id);
      if (out.length >= limit) return;
    }
    for (const child of next.children) {
      stack.push(child);
    }
  }
}

const groupedConflicts = computed<ConflictGroup[]>(() => {
  // 1. Build a per-tab node lookup combining baseNodes with embedded node records inside delete conflicts.
  const tabNodes = new Map<string, Map<string, ShapeNode>>();
  const ensureTabMap = (tabKey: string) => {
    let m = tabNodes.get(tabKey);
    if (!m) {
      m = new Map<string, ShapeNode>();
      tabNodes.set(tabKey, m);
    }
    return m;
  };

  for (const [fullKey, node] of Object.entries(props.baseNodes ?? {})) {
    const sep = fullKey.indexOf("::");
    if (sep < 0) continue;
    const tabKey = fullKey.slice(0, sep);
    const nodeId = fullKey.slice(sep + 2);
    ensureTabMap(tabKey).set(nodeId, node);
  }

  for (const conflict of props.conflicts) {
    if (conflict.kind === "field_modified") continue;
    const tabKey = conflict.tabId ?? "root";
    const map = ensureTabMap(tabKey);
    if (!map.has(conflict.nodeId)) {
      if (isShapeNode(conflict.localValue)) {
        map.set(conflict.nodeId, conflict.localValue);
      } else if (isShapeNode(conflict.remoteValue)) {
        map.set(conflict.nodeId, conflict.remoteValue);
      }
    }
  }

  // 2. Build exact canvas hierarchy per tab (handles groupId, @free/@loose, @in:, geometric Frame containment, cycles).
  const hierarchies = new Map<string, ReturnType<typeof buildHierarchy>>();
  const conflictingUnitRefs = new Map<string, Set<string>>();

  for (const [tabKey, nodeMap] of tabNodes.entries()) {
    hierarchies.set(tabKey, buildHierarchy(nodeMap.values()));
  }

  for (const conflict of props.conflicts) {
    const tabKey = conflict.tabId ?? "root";
    const nodeMap = tabNodes.get(tabKey);
    const hierarchy = hierarchies.get(tabKey);
    const node = nodeMap?.get(conflict.nodeId);
    const unit = node && hierarchy ? unitOf(node, hierarchy) : undefined;
    if (!unit) continue;
    let refSet = conflictingUnitRefs.get(tabKey);
    if (!refSet) {
      refSet = new Set<string>();
      conflictingUnitRefs.set(tabKey, refSet);
    }
    refSet.add(unit.ref);
  }

  const resolveContainerUnit = (tabKey: string, nodeId: string): Unit | null => {
    const node = tabNodes.get(tabKey)?.get(nodeId);
    const hierarchy = hierarchies.get(tabKey);
    const start = node && hierarchy ? unitOf(node, hierarchy) : undefined;
    if (!start) return null;

    const refSet = conflictingUnitRefs.get(tabKey);
    let top: Unit = start;
    for (let at = start.parent; at; at = at.parent) {
      if (refSet?.has(at.ref)) {
        top = at;
      }
    }
    return top;
  };

  // 3. Bucket conflicts by resolved hierarchy unit ref.
  interface Bucket {
    group: ConflictGroup;
    unit: Unit | null;
    nodeIdSet: Set<string>;
    topZ: number;
  }

  const buckets = new Map<string, Bucket>();
  for (const conflict of props.conflicts) {
    const tabId = conflict.tabId ?? null;
    const tabKey = tabId ?? "root";
    const unit = resolveContainerUnit(tabKey, conflict.nodeId);
    const key = unit
      ? unit.nodes.length > 1 || unit.children.length > 0
        ? `${tabKey}::container::${unit.ref}`
        : `${tabKey}::${conflict.nodeId}`
      : `${tabKey}::${conflict.nodeId}`;

    let bucket = buckets.get(key);
    if (!bucket) {
      bucket = {
        unit,
        nodeIdSet: new Set<string>(),
        topZ: -Infinity,
        group: {
          key,
          nodeId: conflict.nodeId,
          nodeName: conflict.nodeName || "Khối chưa đặt tên",
          tabId,
          tabLabel: getTabLabel(tabId),
          isComposite: false,
          isFrameContainer: Boolean(unit?.isFrame),
          nodeIds: [],
          conflicts: [],
          selectedLocalCount: 0,
          selectedRemoteCount: 0,
          preview: null,
        },
      };
      buckets.set(key, bucket);
    }
    bucket.group.conflicts.push(conflict);
    bucket.nodeIdSet.add(conflict.nodeId);
    const nodeZ = tabNodes.get(tabKey)?.get(conflict.nodeId)?.zIndex;
    if (typeof nodeZ === "number" && nodeZ > bucket.topZ) {
      bucket.topZ = nodeZ;
    }
    if (selections[conflict.id] === "keep_remote") {
      bucket.group.selectedRemoteCount += 1;
    } else {
      bucket.group.selectedLocalCount += 1;
    }
  }

  // 4. Finalize names, sibling context for composite previews, zIndex ordering, and previews.
  const entries = Array.from(buckets.values());
  entries.sort((a, b) => {
    const za = Number.isFinite(a.topZ) ? a.topZ : -Infinity;
    const zb = Number.isFinite(b.topZ) ? b.topZ : -Infinity;
    return zb - za;
  });

  const result: ConflictGroup[] = [];
  for (const bucket of entries) {
    const { group, unit, nodeIdSet } = bucket;
    const tabKey = group.tabId ?? "root";
    const nodeMap = tabNodes.get(tabKey);
    group.nodeIds = Array.from(nodeIdSet);

    const hasDeleteConflict = group.conflicts.some((c) => c.kind !== "field_modified");
    const isComponentUnit = Boolean(unit && unit.nodes.length > 1);
    const shouldIncludeContext =
      Boolean(unit) &&
      (isComponentUnit || group.nodeIds.length > 1 || (unit!.isFrame && hasDeleteConflict));

    const siblingIds: string[] = [];
    if (shouldIncludeContext && unit) {
      for (const n of unit.nodes) {
        if (!nodeIdSet.has(n.id)) siblingIds.push(n.id);
      }
      if (siblingIds.length < MAX_COMPOSITE_SIBLINGS) {
        const descendants: string[] = [];
        collectDescendantNodeIds(unit, descendants, MAX_COMPOSITE_SIBLINGS);
        for (const id of descendants) {
          if (!nodeIdSet.has(id) && !siblingIds.includes(id)) {
            siblingIds.push(id);
            if (siblingIds.length >= MAX_COMPOSITE_SIBLINGS) break;
          }
        }
      }
    }

    group.isComposite = group.nodeIds.length > 1 || (isComponentUnit && siblingIds.length > 0);
    group.isFrameContainer = Boolean(unit?.isFrame && group.isComposite);

    // Order expanded detail rows from top layer to bottom layer (matching Layers panel).
    if (group.conflicts.length > 1 && nodeMap) {
      group.conflicts.sort((a, b) => {
        const za = nodeMap.get(a.nodeId)?.zIndex ?? 0;
        const zb = nodeMap.get(b.nodeId)?.zIndex ?? 0;
        return zb - za || a.nodeId.localeCompare(b.nodeId);
      });
    }

    if (group.isComposite) {
      const frameNode = unit?.nodes.find((n) => n.kind === "frame" && n.name?.trim());
      if (frameNode && group.isFrameContainer) {
        group.nodeName = frameNode.name.trim();
      } else {
        const names: string[] = [];
        for (const id of [...group.nodeIds, ...siblingIds]) {
          const n = nodeMap?.get(id);
          if (n?.name?.trim()) names.push(n.name.trim());
        }
        for (const c of group.conflicts) {
          if (c.nodeName?.trim()) names.push(c.nodeName.trim());
        }
        group.nodeName =
          deriveComponentName(names) ??
          frameNode?.name?.trim() ??
          (group.isFrameContainer ? "Khung chưa đặt tên" : "Nhóm khối");
      }
    }

    group.preview = buildGroupPreview(group, siblingIds);
    result.push(group);
  }

  return result;
});

watch(groupedConflicts, (groups) => {
  const activeKeys = new Set(groups.map((g) => g.key));
  for (const key of Object.keys(expandedGroups)) {
    if (!activeKeys.has(key)) {
      delete expandedGroups[key];
    }
  }
});

const localGroupCount = computed(
  () => groupedConflicts.value.filter((g) => g.selectedRemoteCount === 0).length
);
const remoteGroupCount = computed(
  () => groupedConflicts.value.filter((g) => g.selectedLocalCount === 0).length
);
const mixedGroupCount = computed(
  () =>
    groupedConflicts.value.filter((g) => g.selectedLocalCount > 0 && g.selectedRemoteCount > 0)
      .length
);
const allSelected = computed(
  () =>
    props.conflicts.length > 0 &&
    props.conflicts.every(
      (c) => selections[c.id] === "keep_local" || selections[c.id] === "keep_remote"
    )
);

const headerCountLabel = computed(() => {
  const groupCount = groupedConflicts.value.length;
  if (groupCount === 0) return "";
  if (groupCount === 1 && groupedConflicts.value[0].nodeIds.length > 1) {
    return `1 ${groupedConflicts.value[0].isFrameContainer ? "khung" : "nhóm"} · ${groupedConflicts.value[0].nodeIds.length} khối`;
  }
  return groupCount > 1 ? `${groupCount} mục` : "";
});

function selectAll(choice: ResolutionChoice): void {
  if (!props.canEdit || props.resolving) return;
  for (const conflict of props.conflicts) {
    selections[conflict.id] = choice;
  }
}

function selectGroup(group: ConflictGroup, choice: ResolutionChoice): void {
  if (!props.canEdit || props.resolving) return;
  for (const conflict of group.conflicts) {
    selections[conflict.id] = choice;
  }
}

function setChoice(conflictId: string, choice: ResolutionChoice): void {
  if (!props.canEdit || props.resolving) return;
  selections[conflictId] = choice;
}

function toggleGroupDetails(key: string): void {
  expandedGroups[key] = !expandedGroups[key];
}

function handleApplySelected(): void {
  if (!props.canEdit || props.resolving || !allSelected.value) return;
  const choices: ConflictResolutionEntry[] = props.conflicts.map((conflict) => ({
    conflictId: conflict.id,
    choice: selections[conflict.id] ?? "keep_local",
  }));
  emit("resolve", choices);
}

function handleAutoMergeAll(): void {
  if (!props.canEdit || props.resolving) return;
  emit("auto-merge-all");
}

function isUnifiedDeleteGroup(group: ConflictGroup): boolean {
  if (!group.preview) return false;
  if (group.conflicts.length === 1 && group.conflicts[0].kind !== "field_modified") {
    return true;
  }
  if (group.nodeIds.length <= 1) return false;
  const allDeleteConflicts = group.conflicts.every((c) => c.kind !== "field_modified");
  if (!allDeleteConflicts) return false;
  const allLocalNull = group.conflicts.every(
    (c) => c.localValue === null || c.localValue === undefined
  );
  const allRemoteNull = group.conflicts.every(
    (c) => c.remoteValue === null || c.remoteValue === undefined
  );
  return allLocalNull || allRemoteNull;
}

function getGroupDeletedLabel(group: ConflictGroup): string {
  if (!group.isComposite || group.nodeIds.length <= 1) {
    return "Đã xóa khối này";
  }
  const noun = group.isFrameContainer ? "khung" : "nhóm";
  return `Đã xóa ${noun} này`;
}

function isUnifiedTextGroup(group: ConflictGroup): boolean {
  if (!group.preview || group.isComposite || group.conflicts.length !== 1) return false;
  const conflict = group.conflicts[0];
  if (conflict.kind !== "field_modified" || conflict.field !== "text") return false;
  const kind = group.preview.localNode?.kind ?? group.preview.remoteNode?.kind;
  if (kind !== "text" && kind !== "button") return false;
  const localLen = typeof conflict.localValue === "string" ? conflict.localValue.length : 0;
  const remoteLen = typeof conflict.remoteValue === "string" ? conflict.remoteValue.length : 0;
  return localLen <= 120 && remoteLen <= 120;
}

function isMixedGroup(group: ConflictGroup): boolean {
  return group.selectedLocalCount > 0 && group.selectedRemoteCount > 0;
}

function shouldShowDetailRows(group: ConflictGroup): boolean {
  if (isUnifiedDeleteGroup(group) || isUnifiedTextGroup(group)) return false;
  if (group.isComposite && group.nodeIds.length > 1) {
    return Boolean(expandedGroups[group.key]);
  }
  return true;
}

function hasCollapsibleDetails(group: ConflictGroup): boolean {
  return !isUnifiedDeleteGroup(group) && group.isComposite && group.nodeIds.length > 1;
}

type PreviewSide = "local" | "remote" | "merged";

interface ZoomTarget {
  groupKey: string;
  side: PreviewSide;
}

const zoomState = ref<ZoomTarget | null>(null);
const hoveredPreview = ref<ZoomTarget | null>(null);
const focusedPreview = ref<ZoomTarget | null>(null);

const zoomedGroup = computed<ConflictGroup | null>(() => {
  if (!zoomState.value) return null;
  return groupedConflicts.value.find((g) => g.key === zoomState.value!.groupKey) ?? null;
});

const zoomedSide = computed<PreviewSide>(() => zoomState.value?.side ?? "local");

const zoomedPreview = computed(() => {
  const group = zoomedGroup.value;
  if (!group?.preview) return null;
  const side = zoomedSide.value;
  const node =
    side === "local"
      ? group.preview.localNode
      : side === "remote"
        ? group.preview.remoteNode
        : group.preview.mergedNode;
  const nodes = group.isComposite
    ? side === "local"
      ? group.preview.localNodes
      : side === "remote"
        ? group.preview.remoteNodes
        : group.preview.mergedNodes
    : undefined;
  const deleted =
    side === "local"
      ? group.preview.localDeleted
      : side === "remote"
        ? group.preview.remoteDeleted
        : group.preview.mergedDeleted;
  const isSelected =
    side === "local"
      ? group.selectedRemoteCount === 0
      : side === "remote"
        ? group.selectedLocalCount === 0
        : false;
  return {
    group,
    side,
    node,
    nodes,
    deleted,
    isSelected,
  };
});

function setHoveredPreview(groupKey: string, side: PreviewSide | null): void {
  if (side === null) {
    if (hoveredPreview.value?.groupKey === groupKey) {
      hoveredPreview.value = null;
    }
    return;
  }
  hoveredPreview.value = { groupKey, side };
}

function setFocusedPreview(groupKey: string, side: PreviewSide | null): void {
  if (side === null) {
    if (focusedPreview.value?.groupKey === groupKey) {
      focusedPreview.value = null;
    }
    return;
  }
  focusedPreview.value = { groupKey, side };
}

function openZoom(groupKey: string, side: PreviewSide): void {
  const group = groupedConflicts.value.find((g) => g.key === groupKey);
  if (!group?.preview) return;
  zoomState.value = { groupKey, side };
}

function closeZoom(): void {
  zoomState.value = null;
}

function isEditableElement(target: EventTarget | null): boolean {
  if (!(target instanceof HTMLElement)) return false;
  const tag = target.tagName;
  return tag === "INPUT" || tag === "TEXTAREA" || tag === "SELECT" || target.isContentEditable;
}

function handleZoomKeydown(e: KeyboardEvent): void {
  if (!props.open) return;

  if (zoomState.value) {
    if (e.key === "Escape" || e.code === "Space" || e.key === " ") {
      e.preventDefault();
      e.stopPropagation();
      closeZoom();
      return;
    }
    if (e.key === "ArrowLeft") {
      e.preventDefault();
      zoomState.value = { ...zoomState.value, side: "local" };
      return;
    }
    if (e.key === "ArrowRight") {
      e.preventDefault();
      zoomState.value = { ...zoomState.value, side: "remote" };
    }
    return;
  }

  if (e.code === "Space" || e.key === " ") {
    if (e.metaKey || e.ctrlKey || e.altKey || isEditableElement(e.target)) return;
    let target = hoveredPreview.value ?? focusedPreview.value;
    if (!target) {
      // Allow quick Space press when hovering nowhere and only one conflict card is visible.
      if (
        groupedConflicts.value.length === 1 &&
        groupedConflicts.value[0].preview &&
        !(e.target instanceof HTMLButtonElement)
      ) {
        const only = groupedConflicts.value[0];
        const preview = only.preview;
        if (preview) {
          const preferredSide: PreviewSide = only.selectedLocalCount === 0 ? "remote" : "local";
          const deleted = preferredSide === "local" ? preview.localDeleted : preview.remoteDeleted;
          const fallbackSide: PreviewSide = preferredSide === "local" ? "remote" : "local";
          target = { groupKey: only.key, side: deleted ? fallbackSide : preferredSide };
        }
      }
    }
    if (!target) return;
    const group = groupedConflicts.value.find((g) => g.key === target!.groupKey);
    if (!group?.preview) return;
    e.preventDefault();
    e.stopPropagation();
    openZoom(group.key, target.side);
  }
}

watch(
  () => props.open,
  (isOpen) => {
    if (isOpen) {
      window.addEventListener("keydown", handleZoomKeydown, true);
    } else {
      window.removeEventListener("keydown", handleZoomKeydown, true);
      zoomState.value = null;
      hoveredPreview.value = null;
      focusedPreview.value = null;
    }
  },
  { immediate: true }
);

watch(groupedConflicts, (groups) => {
  if (zoomState.value && !groups.some((g) => g.key === zoomState.value!.groupKey)) {
    closeZoom();
  }
});

onBeforeUnmount(() => {
  window.removeEventListener("keydown", handleZoomKeydown, true);
});
</script>

<template>
  <Teleport to="body">
    <div
      v-if="open"
      class="fixed inset-0 z-50 flex items-center justify-center overflow-hidden overscroll-contain bg-black/40 p-4 backdrop-blur-[2px]"
      role="dialog"
      aria-modal="true"
      aria-labelledby="merge-diff-title"
      aria-describedby="merge-diff-desc"
    >
      <div
        class="flex max-h-[84vh] w-full max-w-[780px] flex-col overflow-hidden rounded-2xl border border-[var(--border-default)] bg-[var(--bg-elevated)] text-[var(--text-primary)] shadow-[0_24px_64px_-16px_rgba(9,9,11,0.28)]"
      >
        <!-- Unified Header -->
        <header
          class="flex shrink-0 flex-wrap items-center justify-between gap-x-4 gap-y-2.5 border-b border-[var(--border-default)] px-5 py-3.5"
        >
          <div class="min-w-0 flex-1">
            <div class="flex flex-wrap items-baseline gap-2">
              <h2
                id="merge-diff-title"
                class="text-[15px] leading-6 font-semibold tracking-[-0.015em] text-[var(--text-primary)]"
              >
                Xung đột khi hợp nhất
              </h2>
              <span
                v-if="headerCountLabel"
                class="text-[12px] text-[var(--text-secondary)] tabular-nums"
              >
                {{ headerCountLabel }}
              </span>
            </div>

            <div
              id="merge-diff-desc"
              class="mt-0.5 flex flex-wrap items-center gap-2 text-[12px] leading-5 text-[var(--text-secondary)]"
            >
              <template
                v-if="
                  groupedConflicts.length > 1 &&
                  ((localGroupCount > 0 && remoteGroupCount > 0) || mixedGroupCount > 0)
                "
              >
                <span class="inline-flex items-center gap-1.5">
                  <span
                    class="h-1.5 w-1.5 shrink-0 rounded-full bg-[var(--primary)]"
                    aria-hidden="true"
                  />
                  <span>
                    Của bạn:
                    <strong class="font-semibold text-[var(--text-primary)] tabular-nums">{{
                      localGroupCount
                    }}</strong>
                  </span>
                </span>

                <span class="text-[var(--border-strong)]" aria-hidden="true">·</span>

                <span class="inline-flex items-center gap-1.5">
                  <span
                    class="h-1.5 w-1.5 shrink-0 rounded-full bg-[var(--accent-primary)]"
                    aria-hidden="true"
                  />
                  <span>
                    Từ nhóm:
                    <strong class="font-semibold text-[var(--text-primary)] tabular-nums">{{
                      remoteGroupCount
                    }}</strong>
                  </span>
                </span>

                <template v-if="mixedGroupCount > 0">
                  <span class="text-[var(--border-strong)]" aria-hidden="true">·</span>
                  <span class="inline-flex items-center gap-1.5">
                    <span
                      class="h-1.5 w-1.5 shrink-0 rounded-full bg-[var(--warning)]"
                      aria-hidden="true"
                    />
                    <span>
                      Trộn:
                      <strong class="font-semibold text-[var(--text-primary)] tabular-nums">{{
                        mixedGroupCount
                      }}</strong>
                    </span>
                  </span>
                </template>
              </template>
              <p v-else>
                {{
                  onlineEditorAvatars.length > 1
                    ? "Chỉ cần 1 người áp dụng để đồng bộ cả phòng."
                    : "Chọn phiên bản muốn giữ để tiếp tục."
                }}
              </p>
            </div>
          </div>

          <div
            v-if="onlineEditorAvatars.length > 0 || groupedConflicts.length > 1"
            class="flex shrink-0 items-center gap-3"
          >
            <!-- Online editors avatar stack -->
            <div
              v-if="onlineEditorAvatars.length > 0"
              class="flex shrink-0 items-center"
              :aria-label="`${onlineEditorAvatars.length} người đang online cùng phòng`"
            >
              <div class="flex items-center -space-x-1.5">
                <span
                  v-for="person in visibleHeaderAvatars"
                  :key="person.peerId"
                  :title="person.tooltip"
                  :aria-label="person.tooltip"
                  class="inline-flex h-6 w-6 shrink-0 items-center justify-center rounded-full text-[10px] font-semibold text-white ring-2 ring-[var(--bg-elevated)] transition-transform hover:z-10 hover:scale-105"
                  :style="{ backgroundColor: person.color }"
                >
                  {{ person.initials }}
                </span>
                <span
                  v-if="hiddenHeaderAvatarCount > 0"
                  :title="`Còn ${hiddenHeaderAvatarCount} người khác đang online`"
                  class="inline-flex h-6 w-6 shrink-0 items-center justify-center rounded-full bg-[var(--bg-canvas)] text-[10px] font-semibold text-[var(--text-secondary)] ring-2 ring-[var(--bg-elevated)]"
                >
                  +{{ hiddenHeaderAvatarCount }}
                </span>
              </div>
            </div>

            <span
              v-if="onlineEditorAvatars.length > 0 && groupedConflicts.length > 1"
              class="h-4 w-px shrink-0 bg-[var(--border-default)]"
              aria-hidden="true"
            />

            <!-- Quick-select segmented control (only useful when multiple cards exist) -->
            <div
              v-if="groupedConflicts.length > 1"
              role="group"
              aria-label="Chọn nhanh phiên bản giữ lại"
              class="inline-flex items-center rounded-lg bg-[var(--bg-canvas)] p-0.5"
            >
              <button
                type="button"
                class="cursor-pointer rounded-md px-2.5 py-1 text-[11.5px] font-medium transition focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--accent-primary)] disabled:cursor-not-allowed disabled:opacity-50"
                :class="
                  remoteGroupCount === 0 && mixedGroupCount === 0
                    ? 'bg-[var(--bg-elevated)] text-[var(--text-primary)] shadow-[0_1px_2px_rgba(9,9,11,0.08)]'
                    : 'text-[var(--text-secondary)] hover:text-[var(--text-primary)]'
                "
                :aria-pressed="remoteGroupCount === 0 && mixedGroupCount === 0"
                :disabled="!canEdit || resolving"
                @click="selectAll('keep_local')"
              >
                Giữ hết của bạn
              </button>
              <button
                type="button"
                class="cursor-pointer rounded-md px-2.5 py-1 text-[11.5px] font-medium transition focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--accent-primary)] disabled:cursor-not-allowed disabled:opacity-50"
                :class="
                  localGroupCount === 0 && mixedGroupCount === 0
                    ? 'bg-[var(--bg-elevated)] text-[var(--text-primary)] shadow-[0_1px_2px_rgba(9,9,11,0.08)]'
                    : 'text-[var(--text-secondary)] hover:text-[var(--text-primary)]'
                "
                :aria-pressed="localGroupCount === 0 && mixedGroupCount === 0"
                :disabled="!canEdit || resolving"
                @click="selectAll('keep_remote')"
              >
                Lấy hết từ nhóm
              </button>
            </div>
          </div>
        </header>

        <!-- Body -->
        <div
          class="min-h-0 flex-1 space-y-2.5 overflow-y-auto overscroll-contain bg-[var(--bg-surface)]/45 px-5 py-3"
        >
          <div
            v-if="error"
            class="flex items-start gap-2 rounded-xl border border-[var(--danger)]/25 bg-[var(--danger-soft)] px-3.5 py-2.5 text-[12.5px] text-[var(--danger-text)]"
          >
            <AlertTriangle class="mt-0.5 h-4 w-4 shrink-0" aria-hidden="true" />
            <span>{{ error }}</span>
          </div>

          <div
            v-if="!canEdit"
            class="rounded-xl border border-[var(--warning)]/25 bg-[var(--warning-soft)] px-3.5 py-2.5 text-[12.5px] text-[var(--warning-text)]"
          >
            Bạn đang ở quyền <strong>Chỉ xem</strong> nên không thể ghi đè xung đột của phòng.
          </div>

          <!-- Grouped by Frame / Component Group / Node -->
          <section
            v-for="group in groupedConflicts"
            :key="group.key"
            class="overflow-hidden rounded-xl border border-[var(--border-default)] bg-[var(--bg-elevated)]"
          >
            <header
              class="flex flex-wrap items-center justify-between gap-2 px-3.5 pt-2.5"
              :class="group.preview ? 'pb-1.5' : 'border-b border-[var(--border-default)]/70 pb-2'"
            >
              <div class="flex min-w-0 items-center gap-1.5">
                <Frame
                  v-if="group.isFrameContainer"
                  class="h-3.5 w-3.5 shrink-0 text-[var(--text-secondary)]"
                  aria-hidden="true"
                />
                <Layers
                  v-else
                  class="h-3.5 w-3.5 shrink-0 text-[var(--text-secondary)]"
                  aria-hidden="true"
                />
                <h3 class="truncate text-[12.5px] font-semibold text-[var(--text-primary)]">
                  {{ group.nodeName }}
                </h3>
                <span
                  v-if="group.tabLabel"
                  class="shrink-0 text-[11px] text-[var(--text-secondary)]"
                >
                  {{ group.tabLabel }}
                </span>
                <span
                  v-if="group.isComposite && group.nodeIds.length > 1"
                  class="shrink-0 text-[11px] text-[var(--text-secondary)] tabular-nums"
                >
                  · {{ group.nodeIds.length }} khối
                </span>
                <span
                  v-if="isUnifiedTextGroup(group)"
                  class="shrink-0 text-[11px] text-[var(--text-secondary)]"
                >
                  · Nội dung văn bản
                </span>
                <span
                  v-else-if="
                    group.conflicts.length > 1 &&
                    !(group.isComposite && group.conflicts.length === group.nodeIds.length)
                  "
                  class="shrink-0 text-[11px] text-[var(--text-secondary)] tabular-nums"
                >
                  · {{ group.conflicts.length }} mục
                </span>
              </div>

              <div
                v-if="
                  isMixedGroup(group) || (shouldShowDetailRows(group) && group.conflicts.length > 1)
                "
                class="flex items-center gap-3"
              >
                <span
                  v-if="isMixedGroup(group)"
                  class="inline-flex items-center gap-1.5 text-[11px] font-medium text-[var(--warning)]"
                >
                  <span class="h-1.5 w-1.5 rounded-full bg-[var(--warning)]" aria-hidden="true" />
                  Trộn {{ group.selectedLocalCount }}·{{ group.selectedRemoteCount }}
                </span>

                <div
                  v-if="shouldShowDetailRows(group) && group.conflicts.length > 1"
                  class="flex items-center gap-1 text-[11px]"
                >
                  <button
                    type="button"
                    class="cursor-pointer rounded px-1.5 py-0.5 font-medium transition disabled:cursor-not-allowed disabled:opacity-50"
                    :class="
                      group.selectedRemoteCount === 0
                        ? 'text-[var(--text-primary)]'
                        : 'text-[var(--text-secondary)] hover:bg-[var(--text-primary)]/[0.06] hover:text-[var(--text-primary)]'
                    "
                    :disabled="!canEdit || resolving"
                    @click="selectGroup(group, 'keep_local')"
                  >
                    Của bạn
                  </button>
                  <span class="text-[var(--border-strong)]" aria-hidden="true">/</span>
                  <button
                    type="button"
                    class="cursor-pointer rounded px-1.5 py-0.5 font-medium transition disabled:cursor-not-allowed disabled:opacity-50"
                    :class="
                      group.selectedLocalCount === 0
                        ? 'text-[var(--accent-primary)]'
                        : 'text-[var(--text-secondary)] hover:bg-[var(--text-primary)]/[0.06] hover:text-[var(--text-primary)]'
                    "
                    :disabled="!canEdit || resolving"
                    @click="selectGroup(group, 'keep_remote')"
                  >
                    Từ nhóm
                  </button>
                </div>
              </div>
            </header>

            <!-- Visual side-by-side comparison -->
            <div v-if="group.preview" class="px-3.5 pb-3">
              <div
                class="grid grid-cols-1 gap-2.5"
                :class="isMixedGroup(group) ? 'sm:grid-cols-3' : 'sm:grid-cols-2'"
              >
                <!-- Local preview card -->
                <div
                  class="group/tile relative"
                  @mouseenter="setHoveredPreview(group.key, 'local')"
                  @mouseleave="setHoveredPreview(group.key, null)"
                  @focusin="setFocusedPreview(group.key, 'local')"
                  @focusout="setFocusedPreview(group.key, null)"
                >
                  <button
                    type="button"
                    class="flex h-full w-full cursor-pointer flex-col gap-1.5 rounded-lg border p-2 text-left transition focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--text-primary)] disabled:cursor-not-allowed"
                    :class="
                      group.selectedRemoteCount === 0
                        ? 'border-[var(--text-primary)] bg-[var(--bg-elevated)] shadow-[0_1px_4px_rgba(9,9,11,0.08)]'
                        : group.selectedLocalCount > 0
                          ? 'border-[var(--border-strong)] bg-[var(--bg-elevated)] hover:border-[var(--text-primary)]/70'
                          : 'border-[var(--border-default)] bg-[var(--bg-surface)]/45 opacity-65 hover:border-[var(--border-strong)] hover:opacity-100'
                    "
                    :disabled="!canEdit || resolving"
                    @click="selectGroup(group, 'keep_local')"
                    @dblclick="!group.preview.localDeleted && openZoom(group.key, 'local')"
                  >
                    <div class="flex items-center justify-between gap-2 px-0.5">
                      <span
                        class="truncate text-[11.5px] font-medium"
                        :class="
                          group.selectedRemoteCount === 0
                            ? 'text-[var(--text-primary)]'
                            : 'text-[var(--text-secondary)]'
                        "
                      >
                        Bản của bạn
                      </span>

                      <span
                        class="inline-flex h-4 w-4 shrink-0 items-center justify-center rounded-full transition"
                        :class="
                          group.selectedRemoteCount === 0
                            ? 'bg-[var(--primary)] text-[var(--primary-fg)]'
                            : 'border border-[var(--border-strong)] bg-[var(--bg-elevated)]'
                        "
                        aria-hidden="true"
                      >
                        <Check
                          v-if="group.selectedRemoteCount === 0"
                          class="h-2.5 w-2.5 stroke-[3]"
                        />
                      </span>
                    </div>

                    <ConflictNodePreview
                      :node="group.preview.localNode"
                      :nodes="group.isComposite ? group.preview.localNodes : undefined"
                      :deleted="group.preview.localDeleted"
                      :empty-label="getGroupDeletedLabel(group)"
                      :max-width="group.isComposite ? 260 : 220"
                      :max-height="group.isComposite ? 132 : 84"
                      :scale-ref-min-x="group.preview.scaleRefMinX"
                      :scale-ref-min-y="group.preview.scaleRefMinY"
                      :scale-ref-width="group.preview.scaleRefWidth"
                      :scale-ref-height="group.preview.scaleRefHeight"
                      :show-coords="group.preview.showCoords"
                    />
                  </button>

                  <button
                    v-if="!group.preview.localDeleted"
                    type="button"
                    title="Phóng to xem rõ (Space)"
                    :aria-label="`Phóng to bản của bạn - ${group.nodeName}`"
                    class="absolute right-3.5 bottom-3.5 inline-flex h-6 w-6 cursor-pointer items-center justify-center rounded-md bg-[var(--bg-elevated)]/90 text-[var(--text-secondary)] opacity-0 shadow-sm backdrop-blur-sm transition hover:bg-[var(--bg-elevated)] hover:text-[var(--text-primary)] focus-visible:opacity-100 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--text-primary)] group-hover/tile:opacity-100"
                    @click.stop="openZoom(group.key, 'local')"
                  >
                    <Maximize2 class="h-3.5 w-3.5" aria-hidden="true" />
                  </button>
                </div>

                <!-- Remote preview card -->
                <div
                  class="group/tile relative"
                  @mouseenter="setHoveredPreview(group.key, 'remote')"
                  @mouseleave="setHoveredPreview(group.key, null)"
                  @focusin="setFocusedPreview(group.key, 'remote')"
                  @focusout="setFocusedPreview(group.key, null)"
                >
                  <button
                    type="button"
                    class="flex h-full w-full cursor-pointer flex-col gap-1.5 rounded-lg border p-2 text-left transition focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--accent-primary)] disabled:cursor-not-allowed"
                    :class="
                      group.selectedLocalCount === 0
                        ? 'border-[var(--accent-primary)] bg-[var(--bg-elevated)] shadow-[0_1px_4px_rgba(37,99,235,0.14)]'
                        : group.selectedRemoteCount > 0
                          ? 'border-[var(--border-strong)] bg-[var(--bg-elevated)] hover:border-[var(--accent-primary)]/70'
                          : 'border-[var(--border-default)] bg-[var(--bg-surface)]/45 opacity-65 hover:border-[var(--border-strong)] hover:opacity-100'
                    "
                    :disabled="!canEdit || resolving"
                    @click="selectGroup(group, 'keep_remote')"
                    @dblclick="!group.preview.remoteDeleted && openZoom(group.key, 'remote')"
                  >
                    <div class="flex items-center justify-between gap-2 px-0.5">
                      <span
                        class="truncate text-[11.5px] font-medium"
                        :class="
                          group.selectedLocalCount === 0
                            ? 'text-[var(--accent-primary)]'
                            : 'text-[var(--text-secondary)]'
                        "
                      >
                        Bản từ nhóm
                      </span>

                      <span
                        class="inline-flex h-4 w-4 shrink-0 items-center justify-center rounded-full transition"
                        :class="
                          group.selectedLocalCount === 0
                            ? 'bg-[var(--accent-solid)] text-white'
                            : 'border border-[var(--border-strong)] bg-[var(--bg-elevated)]'
                        "
                        aria-hidden="true"
                      >
                        <Check
                          v-if="group.selectedLocalCount === 0"
                          class="h-2.5 w-2.5 stroke-[3]"
                        />
                      </span>
                    </div>

                    <ConflictNodePreview
                      :node="group.preview.remoteNode"
                      :nodes="group.isComposite ? group.preview.remoteNodes : undefined"
                      :deleted="group.preview.remoteDeleted"
                      :empty-label="getGroupDeletedLabel(group)"
                      :max-width="group.isComposite ? 260 : 220"
                      :max-height="group.isComposite ? 132 : 84"
                      :scale-ref-min-x="group.preview.scaleRefMinX"
                      :scale-ref-min-y="group.preview.scaleRefMinY"
                      :scale-ref-width="group.preview.scaleRefWidth"
                      :scale-ref-height="group.preview.scaleRefHeight"
                      :show-coords="group.preview.showCoords"
                    />
                  </button>

                  <button
                    v-if="!group.preview.remoteDeleted"
                    type="button"
                    title="Phóng to xem rõ (Space)"
                    :aria-label="`Phóng to bản từ nhóm - ${group.nodeName}`"
                    class="absolute right-3.5 bottom-3.5 inline-flex h-6 w-6 cursor-pointer items-center justify-center rounded-md bg-[var(--bg-elevated)]/90 text-[var(--text-secondary)] opacity-0 shadow-sm backdrop-blur-sm transition hover:bg-[var(--bg-elevated)] hover:text-[var(--text-primary)] focus-visible:opacity-100 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--accent-primary)] group-hover/tile:opacity-100"
                    @click.stop="openZoom(group.key, 'remote')"
                  >
                    <Maximize2 class="h-3.5 w-3.5" aria-hidden="true" />
                  </button>
                </div>

                <!-- Hybrid live preview when mixed -->
                <div
                  v-if="isMixedGroup(group)"
                  class="group/tile relative flex flex-col gap-1.5 rounded-lg border border-[var(--warning)]/40 bg-[var(--warning-soft)]/35 p-2 text-left"
                  @mouseenter="setHoveredPreview(group.key, 'merged')"
                  @mouseleave="setHoveredPreview(group.key, null)"
                  @dblclick="!group.preview.mergedDeleted && openZoom(group.key, 'merged')"
                >
                  <div class="flex items-center justify-between gap-2 px-0.5">
                    <span class="text-[11.5px] font-medium text-[var(--text-primary)]">
                      Kết quả hợp nhất
                    </span>
                    <span class="text-[10.5px] font-medium text-[var(--warning)]">Đang trộn</span>
                  </div>
                  <ConflictNodePreview
                    :node="group.preview.mergedNode"
                    :nodes="group.isComposite ? group.preview.mergedNodes : undefined"
                    :deleted="group.preview.mergedDeleted"
                    :empty-label="getGroupDeletedLabel(group)"
                    :max-width="group.isComposite ? 260 : 220"
                    :max-height="group.isComposite ? 132 : 84"
                    :scale-ref-min-x="group.preview.scaleRefMinX"
                    :scale-ref-min-y="group.preview.scaleRefMinY"
                    :scale-ref-width="group.preview.scaleRefWidth"
                    :scale-ref-height="group.preview.scaleRefHeight"
                    :show-coords="group.preview.showCoords"
                  />

                  <button
                    v-if="!group.preview.mergedDeleted"
                    type="button"
                    title="Phóng to xem rõ (Space)"
                    :aria-label="`Phóng to kết quả hợp nhất - ${group.nodeName}`"
                    class="absolute right-3.5 bottom-3.5 inline-flex h-6 w-6 cursor-pointer items-center justify-center rounded-md bg-[var(--bg-elevated)]/90 text-[var(--text-secondary)] opacity-0 shadow-sm backdrop-blur-sm transition hover:bg-[var(--bg-elevated)] hover:text-[var(--text-primary)] focus-visible:opacity-100 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--warning)] group-hover/tile:opacity-100"
                    @click.stop="openZoom(group.key, 'merged')"
                  >
                    <Maximize2 class="h-3.5 w-3.5" aria-hidden="true" />
                  </button>
                </div>
              </div>
            </div>

            <!-- Collapsible toggle for multi-node non-uniform conflicts -->
            <div
              v-if="hasCollapsibleDetails(group)"
              class="border-t border-[var(--border-default)]/75 bg-[var(--bg-surface)]/35 px-4 py-1.5"
            >
              <button
                type="button"
                class="inline-flex cursor-pointer items-center gap-1.5 text-[11.5px] font-medium text-[var(--text-secondary)] transition hover:text-[var(--text-primary)]"
                :aria-expanded="Boolean(expandedGroups[group.key])"
                @click="toggleGroupDetails(group.key)"
              >
                <ChevronUp
                  v-if="expandedGroups[group.key]"
                  class="h-3.5 w-3.5"
                  aria-hidden="true"
                />
                <ChevronDown v-else class="h-3.5 w-3.5" aria-hidden="true" />
                <span>
                  {{
                    expandedGroups[group.key]
                      ? "Ẩn chi tiết từng phần"
                      : `Xem chi tiết ${group.conflicts.length} mục xung đột`
                  }}
                </span>
              </button>
            </div>

            <!-- Field diff rows -->
            <div
              v-if="shouldShowDetailRows(group)"
              class="divide-y divide-[var(--border-default)]/70"
              :class="group.preview ? 'border-t border-[var(--border-default)]/75' : ''"
            >
              <div
                v-for="conflict in group.conflicts"
                :key="conflict.id"
                class="grid grid-cols-1 gap-2.5 px-4 py-3 md:grid-cols-[172px_1fr] md:items-start"
              >
                <!-- Field column -->
                <div class="flex items-start gap-2 md:pt-2">
                  <Palette
                    v-if="getFieldMeta(conflict).category === 'style'"
                    class="mt-0.5 h-3.5 w-3.5 shrink-0 text-[var(--text-secondary)]"
                    aria-hidden="true"
                  />
                  <Type
                    v-else-if="getFieldMeta(conflict).category === 'text'"
                    class="mt-0.5 h-3.5 w-3.5 shrink-0 text-[var(--text-secondary)]"
                    aria-hidden="true"
                  />
                  <Move
                    v-else-if="getFieldMeta(conflict).category === 'layout'"
                    class="mt-0.5 h-3.5 w-3.5 shrink-0 text-[var(--text-secondary)]"
                    aria-hidden="true"
                  />
                  <Trash2
                    v-else-if="getFieldMeta(conflict).category === 'delete'"
                    class="mt-0.5 h-3.5 w-3.5 shrink-0 text-[var(--danger)]/85"
                    aria-hidden="true"
                  />
                  <SlidersHorizontal
                    v-else
                    class="mt-0.5 h-3.5 w-3.5 shrink-0 text-[var(--text-secondary)]"
                    aria-hidden="true"
                  />
                  <div class="min-w-0">
                    <p
                      v-if="group.isComposite && group.nodeIds.length > 1"
                      class="truncate text-[11px] font-medium text-[var(--text-secondary)]"
                    >
                      {{ shortPartName(group, conflict) }}
                    </p>
                    <p class="truncate text-[12.5px] font-medium text-[var(--text-primary)]">
                      {{ getFieldMeta(conflict).label }}
                    </p>
                  </div>
                </div>

                <!-- Choice buttons -->
                <div
                  class="grid grid-cols-1 gap-2.5 sm:grid-cols-2"
                  role="radiogroup"
                  :aria-label="`${group.nodeName} - ${getFieldMeta(conflict).label}`"
                >
                  <button
                    v-for="side in getSideOptions(conflict)"
                    :key="side.choice"
                    type="button"
                    role="radio"
                    :aria-checked="isChoiceSelected(conflict.id, side.choice)"
                    class="flex h-full cursor-pointer flex-col gap-1.5 rounded-lg border px-3 py-2.5 text-left transition focus-visible:outline-none focus-visible:ring-2 disabled:cursor-not-allowed disabled:opacity-60"
                    :class="
                      isChoiceSelected(conflict.id, side.choice)
                        ? side.choice === 'keep_local'
                          ? 'border-[var(--text-primary)] bg-[var(--bg-elevated)] focus-visible:ring-[var(--text-primary)]'
                          : 'border-[var(--accent-primary)] bg-[var(--bg-elevated)] focus-visible:ring-[var(--accent-primary)]'
                        : 'border-[var(--border-default)] bg-[var(--bg-surface)]/45 opacity-70 hover:border-[var(--border-strong)] hover:opacity-100 focus-visible:ring-[var(--border-strong)]'
                    "
                    :disabled="!canEdit || resolving"
                    @click="setChoice(conflict.id, side.choice)"
                  >
                    <div class="flex items-center justify-between gap-2">
                      <span
                        class="text-[11px] font-medium"
                        :class="
                          isChoiceSelected(conflict.id, side.choice)
                            ? side.choice === 'keep_local'
                              ? 'text-[var(--text-primary)]'
                              : 'text-[var(--accent-primary)]'
                            : 'text-[var(--text-secondary)]'
                        "
                      >
                        {{ side.label }}
                      </span>

                      <span
                        class="inline-flex h-4 w-4 shrink-0 items-center justify-center rounded-full transition"
                        :class="
                          isChoiceSelected(conflict.id, side.choice)
                            ? side.choice === 'keep_local'
                              ? 'bg-[var(--primary)] text-[var(--primary-fg)]'
                              : 'bg-[var(--accent-solid)] text-white'
                            : 'border border-[var(--border-strong)] bg-[var(--bg-elevated)]'
                        "
                        aria-hidden="true"
                      >
                        <Check
                          v-if="isChoiceSelected(conflict.id, side.choice)"
                          class="h-2.5 w-2.5 stroke-[3]"
                        />
                      </span>
                    </div>

                    <!-- Color value -->
                    <div v-if="side.isColor" class="flex items-center gap-2 pt-0.5">
                      <span
                        class="h-4 w-4 shrink-0 rounded border border-[var(--border-strong)]"
                        :style="{ backgroundColor: String(side.value) }"
                      />
                      <span class="font-mono text-[12px] font-medium text-[var(--text-primary)]">
                        {{ String(side.value).toUpperCase() }}
                      </span>
                    </div>

                    <!-- Deleted / Node summary -->
                    <div v-else-if="side.isDeleteConflict" class="pt-0.5 text-[12px]">
                      <div
                        v-if="!side.nodeSummary"
                        class="inline-flex items-center gap-1.5 font-medium text-[var(--danger)]/90"
                      >
                        <Trash2 class="h-3.5 w-3.5" aria-hidden="true" />
                        <span>Đã xóa khối này</span>
                      </div>
                      <template v-else>
                        <div
                          class="flex items-center gap-1.5 font-medium text-[var(--text-primary)]"
                        >
                          <span
                            v-if="side.nodeSummary.fill"
                            class="h-2.5 w-2.5 shrink-0 rounded-sm border border-[var(--border-strong)]"
                            :style="{ backgroundColor: side.nodeSummary.fill }"
                          />
                          <span>{{ side.nodeSummary.kindLabel }}</span>
                          <span
                            v-if="side.nodeSummary.size"
                            class="text-[11px] font-normal text-[var(--text-secondary)] tabular-nums"
                          >
                            · {{ side.nodeSummary.size }}
                          </span>
                        </div>
                        <p
                          v-if="side.nodeSummary.text"
                          class="mt-0.5 truncate text-[11.5px] text-[var(--text-secondary)]"
                        >
                          “{{ side.nodeSummary.text }}”
                        </p>
                      </template>
                    </div>

                    <!-- Scalar / Text value -->
                    <p
                      v-else
                      class="pt-0.5 text-[12.5px] leading-snug break-words text-[var(--text-primary)]"
                      :class="{ 'italic text-[var(--text-secondary)]': side.isEmptyScalar }"
                    >
                      {{ side.formattedValue }}
                    </p>
                  </button>
                </div>
              </div>
            </div>
          </section>
        </div>

        <!-- Footer -->
        <footer
          class="flex shrink-0 flex-wrap items-center justify-between gap-3 border-t border-[var(--border-default)] bg-[var(--bg-elevated)] px-5 py-3"
        >
          <button
            type="button"
            title="Để hệ thống tự động hợp nhất thay đổi của cả hai bên"
            class="inline-flex cursor-pointer items-center gap-1.5 rounded-lg px-3 py-1.5 text-[12.5px] font-medium text-[var(--text-secondary)] transition hover:bg-[var(--text-primary)]/[0.06] hover:text-[var(--text-primary)] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--accent-primary)] disabled:cursor-not-allowed disabled:opacity-50"
            :disabled="!canEdit || resolving"
            @click="handleAutoMergeAll"
          >
            Tự động hợp nhất
          </button>

          <button
            type="button"
            class="inline-flex cursor-pointer items-center gap-2 rounded-lg bg-[var(--primary)] px-4 py-1.5 text-[12.5px] font-medium text-[var(--primary-fg)] transition hover:opacity-90 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--accent-primary)] disabled:cursor-not-allowed disabled:opacity-50"
            :disabled="!canEdit || resolving || !allSelected"
            @click="handleApplySelected"
          >
            <Loader2 v-if="resolving" class="h-3.5 w-3.5 animate-spin" aria-hidden="true" />
            <span>Áp dụng lựa chọn</span>
          </button>
        </footer>
      </div>
    </div>

    <!-- Quick Look preview lightbox -->
    <div
      v-if="open && zoomedPreview"
      class="fixed inset-0 z-[60] flex items-center justify-center overflow-hidden overscroll-contain bg-black/55 p-6 backdrop-blur-[2px]"
      role="dialog"
      aria-modal="true"
      :aria-label="`Xem lớn ${zoomedPreview.group.nodeName}`"
      @click.self="closeZoom"
    >
      <div
        class="flex max-h-[88vh] w-full max-w-[760px] flex-col overflow-hidden rounded-2xl border border-[var(--border-default)] bg-[var(--bg-elevated)] text-[var(--text-primary)] shadow-[0_28px_72px_-16px_rgba(9,9,11,0.42)]"
      >
        <header
          class="flex shrink-0 items-center justify-between gap-3 border-b border-[var(--border-default)] px-5 py-3"
        >
          <div class="flex min-w-0 items-center gap-2">
            <Frame
              v-if="zoomedPreview.group.isFrameContainer"
              class="h-4 w-4 shrink-0 text-[var(--text-secondary)]"
              aria-hidden="true"
            />
            <Layers
              v-else
              class="h-4 w-4 shrink-0 text-[var(--text-secondary)]"
              aria-hidden="true"
            />
            <h3 class="truncate text-[14px] font-semibold text-[var(--text-primary)]">
              {{ zoomedPreview.group.nodeName }}
            </h3>
          </div>

          <button
            type="button"
            title="Đóng (Space / Esc)"
            aria-label="Đóng xem lớn"
            class="inline-flex h-7 w-7 shrink-0 cursor-pointer items-center justify-center rounded-md text-[var(--text-secondary)] transition hover:bg-[var(--text-primary)]/[0.06] hover:text-[var(--text-primary)] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--text-primary)]"
            @click="closeZoom"
          >
            <X class="h-4 w-4" aria-hidden="true" />
          </button>
        </header>

        <div
          class="flex min-h-[320px] flex-1 items-center justify-center overflow-auto overscroll-contain p-5"
        >
          <ConflictNodePreview
            :node="zoomedPreview.node"
            :nodes="zoomedPreview.nodes"
            :deleted="zoomedPreview.deleted"
            :empty-label="getGroupDeletedLabel(zoomedPreview.group)"
            :max-width="640"
            :max-height="420"
            :max-scale="2"
            :scale-ref-min-x="zoomedPreview.group.preview?.scaleRefMinX"
            :scale-ref-min-y="zoomedPreview.group.preview?.scaleRefMinY"
            :scale-ref-width="zoomedPreview.group.preview?.scaleRefWidth"
            :scale-ref-height="zoomedPreview.group.preview?.scaleRefHeight"
            :show-coords="zoomedPreview.group.preview?.showCoords"
          />
        </div>

        <footer
          class="flex shrink-0 flex-wrap items-center justify-between gap-3 border-t border-[var(--border-default)] px-5 py-3"
        >
          <div class="inline-flex items-center rounded-lg bg-[var(--bg-canvas)] p-0.5">
            <button
              type="button"
              class="cursor-pointer rounded-md px-3 py-1 text-[12px] font-medium transition"
              :class="
                zoomedPreview.side === 'local'
                  ? 'bg-[var(--bg-elevated)] text-[var(--text-primary)] shadow-[0_1px_2px_rgba(9,9,11,0.08)]'
                  : 'text-[var(--text-secondary)] hover:text-[var(--text-primary)]'
              "
              @click="openZoom(zoomedPreview.group.key, 'local')"
            >
              Bản của bạn
            </button>
            <button
              type="button"
              class="cursor-pointer rounded-md px-3 py-1 text-[12px] font-medium transition"
              :class="
                zoomedPreview.side === 'remote'
                  ? 'bg-[var(--bg-elevated)] text-[var(--accent-primary)] shadow-[0_1px_2px_rgba(9,9,11,0.08)]'
                  : 'text-[var(--text-secondary)] hover:text-[var(--text-primary)]'
              "
              @click="openZoom(zoomedPreview.group.key, 'remote')"
            >
              Bản từ nhóm
            </button>
            <button
              v-if="isMixedGroup(zoomedPreview.group)"
              type="button"
              class="cursor-pointer rounded-md px-3 py-1 text-[12px] font-medium transition"
              :class="
                zoomedPreview.side === 'merged'
                  ? 'bg-[var(--bg-elevated)] text-[var(--warning)] shadow-[0_1px_2px_rgba(9,9,11,0.08)]'
                  : 'text-[var(--text-secondary)] hover:text-[var(--text-primary)]'
              "
              @click="openZoom(zoomedPreview.group.key, 'merged')"
            >
              Đang trộn
            </button>
          </div>

          <template v-if="zoomedPreview.side !== 'merged'">
            <span
              v-if="zoomedPreview.isSelected"
              class="inline-flex items-center gap-1.5 text-[12px] font-medium text-[var(--text-secondary)]"
            >
              <Check class="h-3.5 w-3.5 stroke-[2.5]" aria-hidden="true" />
              Đang chọn
            </span>
            <button
              v-else
              type="button"
              :disabled="!canEdit || resolving"
              class="inline-flex cursor-pointer items-center gap-1.5 rounded-lg px-3.5 py-1.5 text-[12px] font-medium transition hover:opacity-90 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--accent-primary)] disabled:cursor-not-allowed disabled:opacity-50"
              :class="
                zoomedPreview.side === 'local'
                  ? 'bg-[var(--primary)] text-[var(--primary-fg)]'
                  : 'bg-[var(--accent-solid)] text-white'
              "
              @click="
                selectGroup(
                  zoomedPreview.group,
                  zoomedPreview.side === 'local' ? 'keep_local' : 'keep_remote'
                )
              "
            >
              Chọn bản này
            </button>
          </template>
        </footer>
      </div>
    </div>
  </Teleport>
</template>
