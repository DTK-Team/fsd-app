<script setup lang="ts">
import { computed, reactive, watch } from "vue";
import {
  AlertTriangle,
  Check,
  Layers,
  Loader2,
  Move,
  Palette,
  SlidersHorizontal,
  Trash2,
  Type,
} from "lucide-vue-next";
import type { ConflictResolutionEntry, NodeConflict, ShapeNode } from "@drawteam/contract";
import type { RoomPeerPresence } from "../../adapters/backendAdapter";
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
  localDeleted: boolean;
  remoteDeleted: boolean;
  mergedDeleted: boolean;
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
  conflicts: NodeConflict[];
  selectedLocalCount: number;
  selectedRemoteCount: number;
  preview: GroupPreview | null;
}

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

const PEER_COLORS = ["#10b981", "#7c3aed", "#d97706", "#2563eb", "#db2777", "#0891b2"] as const;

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

function isNodeRecord(val: unknown): val is Record<string, unknown> {
  return typeof val === "object" && val !== null && !Array.isArray(val) && "kind" in val;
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

function summarizeNodeObject(node: Record<string, unknown>): {
  kindLabel: string;
  text: string | null;
  size: string | null;
  fill: string | null;
} {
  const kindRaw = typeof node.kind === "string" ? node.kind : "";
  const kindLabel = ENUM_LABELS[kindRaw] ?? (kindRaw || "Khối");
  const text = typeof node.text === "string" && node.text.trim() ? node.text.trim() : null;
  const w = typeof node.width === "number" ? Math.round(node.width) : null;
  const h = typeof node.height === "number" ? Math.round(node.height) : null;
  const size = w !== null && h !== null ? `${w}×${h}px` : null;
  const style =
    typeof node.style === "object" && node.style !== null
      ? (node.style as Record<string, unknown>)
      : null;
  const fill =
    style && typeof style.fill === "string" && HEX_COLOR_RE.test(style.fill.trim())
      ? style.fill.trim().toUpperCase()
      : null;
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
    const nodeSummary = isDeleteConflict && isNodeRecord(value) ? summarizeNodeObject(value) : null;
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
    (next.style as unknown as Record<string, unknown>)[styleKey] = value;
    return next;
  }
  if (!field || field === "*" || UNSAFE_KEYS.has(field)) return next;
  (next as unknown as Record<string, unknown>)[field] = value;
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
      if (isNodeRecord(val)) {
        current = cloneShapeNode(val as unknown as ShapeNode);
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

function buildGroupPreview(key: string, conflicts: readonly NodeConflict[]): GroupPreview | null {
  const baseNode = props.baseNodes?.[key] ?? null;
  const hasEmbeddedNode = conflicts.some(
    (c) =>
      c.kind !== "field_modified" && (isNodeRecord(c.localValue) || isNodeRecord(c.remoteValue))
  );
  if (!baseNode && !hasEmbeddedNode) return null;

  const localRes = resolveSideNode(conflicts, baseNode, () => "local");
  const remoteRes = resolveSideNode(conflicts, baseNode, () => "remote");
  const mergedRes = resolveSideNode(conflicts, baseNode, (c) =>
    selections[c.id] === "keep_remote" ? "remote" : "local"
  );

  const candidates = [localRes.node, remoteRes.node, mergedRes.node].filter(
    (n): n is ShapeNode => n !== null
  );
  const scaleRefWidth = candidates.reduce((m, n) => Math.max(m, n.width || 0), 1);
  const scaleRefHeight = candidates.reduce((m, n) => Math.max(m, n.height || 0), 1);
  const showCoords = conflicts.some((c) => LAYOUT_FIELDS.has(c.field));

  return {
    localNode: localRes.node,
    remoteNode: remoteRes.node,
    mergedNode: mergedRes.node,
    localDeleted: localRes.deleted,
    remoteDeleted: remoteRes.deleted,
    mergedDeleted: mergedRes.deleted,
    scaleRefWidth,
    scaleRefHeight,
    showCoords,
  };
}

const groupedConflicts = computed<ConflictGroup[]>(() => {
  const map = new Map<string, ConflictGroup>();
  for (const conflict of props.conflicts) {
    const tabId = conflict.tabId ?? null;
    const key = `${tabId ?? "root"}::${conflict.nodeId}`;
    let group = map.get(key);
    if (!group) {
      group = {
        key,
        nodeId: conflict.nodeId,
        nodeName: conflict.nodeName || "Khối chưa đặt tên",
        tabId,
        tabLabel: getTabLabel(tabId),
        conflicts: [],
        selectedLocalCount: 0,
        selectedRemoteCount: 0,
        preview: null,
      };
      map.set(key, group);
    }
    group.conflicts.push(conflict);
    if (selections[conflict.id] === "keep_remote") {
      group.selectedRemoteCount += 1;
    } else {
      group.selectedLocalCount += 1;
    }
  }
  for (const group of map.values()) {
    group.preview = buildGroupPreview(group.key, group.conflicts);
  }
  return Array.from(map.values());
});

const localCount = computed(
  () => props.conflicts.filter((c) => selections[c.id] !== "keep_remote").length
);
const remoteCount = computed(() => props.conflicts.length - localCount.value);
const allSelected = computed(
  () =>
    props.conflicts.length > 0 &&
    props.conflicts.every(
      (c) => selections[c.id] === "keep_local" || selections[c.id] === "keep_remote"
    )
);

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

function isSingleDeleteConflict(group: ConflictGroup): boolean {
  return (
    Boolean(group.preview) &&
    group.conflicts.length === 1 &&
    group.conflicts[0].kind !== "field_modified"
  );
}

function getSingleDeleteSize(group: ConflictGroup): string | null {
  if (!isSingleDeleteConflict(group) || !group.preview) return null;
  const node = group.preview.localNode ?? group.preview.remoteNode;
  if (!node) return null;
  const w = Math.round(node.width);
  const h = Math.round(node.height);
  return `${w}×${h}px`;
}

function isMixedGroup(group: ConflictGroup): boolean {
  return group.selectedLocalCount > 0 && group.selectedRemoteCount > 0;
}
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
        <!-- Header -->
        <header class="shrink-0 border-b border-[var(--border-default)]">
          <div class="flex items-start justify-between gap-4 px-5 py-4">
            <div class="min-w-0 flex-1">
              <div class="flex flex-wrap items-baseline gap-2">
                <h2
                  id="merge-diff-title"
                  class="text-[15px] leading-6 font-semibold tracking-[-0.015em] text-[var(--text-primary)]"
                >
                  Xung đột khi hợp nhất
                </h2>
                <span
                  v-if="conflicts.length > 1"
                  class="text-[12px] text-[var(--text-secondary)] tabular-nums"
                >
                  {{
                    groupedConflicts.length > 1
                      ? `${conflicts.length} mục · ${groupedConflicts.length} khối`
                      : `${conflicts.length} mục`
                  }}
                </span>
              </div>
              <p
                id="merge-diff-desc"
                class="mt-0.5 text-[12.5px] leading-relaxed text-[var(--text-secondary)]"
              >
                {{
                  onlineEditorAvatars.length > 1
                    ? "Chọn phiên bản muốn giữ. Chỉ cần 1 người áp dụng để đồng bộ cả phòng."
                    : "Chọn phiên bản muốn giữ để tiếp tục."
                }}
              </p>
            </div>

            <!-- Online editors avatar stack -->
            <div
              v-if="onlineEditorAvatars.length > 0"
              class="flex shrink-0 items-center pt-0.5"
              :aria-label="`${onlineEditorAvatars.length} người đang online cùng phòng`"
            >
              <div class="flex items-center -space-x-1.5">
                <span
                  v-for="person in visibleHeaderAvatars"
                  :key="person.peerId"
                  :title="person.tooltip"
                  :aria-label="person.tooltip"
                  class="inline-flex h-7 w-7 shrink-0 items-center justify-center rounded-full text-[10px] font-semibold text-white ring-2 ring-[var(--bg-elevated)] transition-transform hover:z-10 hover:scale-105"
                  :style="{ backgroundColor: person.color }"
                >
                  {{ person.initials }}
                </span>
                <span
                  v-if="hiddenHeaderAvatarCount > 0"
                  :title="`Còn ${hiddenHeaderAvatarCount} người khác đang online`"
                  class="inline-flex h-7 w-7 shrink-0 items-center justify-center rounded-full bg-[var(--bg-canvas)] text-[10px] font-semibold text-[var(--text-secondary)] ring-2 ring-[var(--bg-elevated)]"
                >
                  +{{ hiddenHeaderAvatarCount }}
                </span>
              </div>
            </div>
          </div>

          <!-- Bulk toolbar (only useful when multiple conflicts exist) -->
          <div
            v-if="conflicts.length > 1"
            class="flex flex-wrap items-center justify-between gap-2 border-t border-[var(--border-default)]/70 bg-[var(--bg-surface)]/55 px-5 py-2.5"
          >
            <div class="flex items-center gap-3 text-[12px] text-[var(--text-secondary)]">
              <span class="inline-flex items-center gap-1.5">
                <span
                  class="h-1.5 w-1.5 shrink-0 rounded-full bg-[var(--primary)]"
                  aria-hidden="true"
                />
                <span>
                  Của bạn:
                  <strong class="font-semibold text-[var(--text-primary)] tabular-nums">{{
                    localCount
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
                    remoteCount
                  }}</strong>
                </span>
              </span>
            </div>

            <div class="inline-flex items-center rounded-lg bg-[var(--bg-canvas)] p-0.5">
              <button
                type="button"
                class="cursor-pointer rounded-md px-2.5 py-1 text-[11.5px] font-medium transition disabled:cursor-not-allowed disabled:opacity-50"
                :class="
                  remoteCount === 0
                    ? 'bg-[var(--bg-elevated)] text-[var(--text-primary)] shadow-[0_1px_2px_rgba(9,9,11,0.08)]'
                    : 'text-[var(--text-secondary)] hover:text-[var(--text-primary)]'
                "
                :disabled="!canEdit || resolving"
                @click="selectAll('keep_local')"
              >
                Giữ hết của bạn
              </button>
              <button
                type="button"
                class="cursor-pointer rounded-md px-2.5 py-1 text-[11.5px] font-medium transition disabled:cursor-not-allowed disabled:opacity-50"
                :class="
                  localCount === 0
                    ? 'bg-[var(--bg-elevated)] text-[var(--text-primary)] shadow-[0_1px_2px_rgba(9,9,11,0.08)]'
                    : 'text-[var(--text-secondary)] hover:text-[var(--text-primary)]'
                "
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
          class="min-h-0 flex-1 space-y-3.5 overflow-y-auto overscroll-contain bg-[var(--bg-surface)]/45 px-5 py-4"
        >
          <div
            v-if="error"
            class="flex items-start gap-2 rounded-xl border border-[var(--danger)]/25 bg-[var(--danger-soft)] px-3.5 py-2.5 text-[12.5px] text-[var(--danger)]"
          >
            <AlertTriangle class="mt-0.5 h-4 w-4 shrink-0" aria-hidden="true" />
            <span>{{ error }}</span>
          </div>

          <div
            v-if="!canEdit"
            class="rounded-xl border border-[var(--warning)]/25 bg-[var(--warning-soft)] px-3.5 py-2.5 text-[12.5px] text-[var(--warning)]"
          >
            Bạn đang ở quyền <strong>Chỉ xem</strong> nên không thể ghi đè xung đột của phòng.
          </div>

          <!-- Grouped by Node -->
          <section
            v-for="group in groupedConflicts"
            :key="group.key"
            class="overflow-hidden rounded-xl border border-[var(--border-default)] bg-[var(--bg-elevated)]"
          >
            <header
              class="flex flex-wrap items-center justify-between gap-2 border-b border-[var(--border-default)]/75 px-4 py-2.5"
            >
              <div class="flex min-w-0 items-center gap-2">
                <Layers
                  class="h-3.5 w-3.5 shrink-0 text-[var(--text-secondary)]"
                  aria-hidden="true"
                />
                <h3 class="truncate text-[13px] font-semibold text-[var(--text-primary)]">
                  {{ group.nodeName }}
                </h3>
                <span
                  v-if="group.tabLabel"
                  class="shrink-0 text-[11.5px] text-[var(--text-secondary)]"
                >
                  {{ group.tabLabel }}
                </span>
                <span
                  v-if="getSingleDeleteSize(group)"
                  class="shrink-0 text-[11.5px] text-[var(--text-secondary)] tabular-nums"
                >
                  · {{ getSingleDeleteSize(group) }}
                </span>
                <span
                  v-else-if="group.conflicts.length > 1"
                  class="shrink-0 text-[11.5px] text-[var(--text-secondary)] tabular-nums"
                >
                  · {{ group.conflicts.length }} mục
                </span>
              </div>

              <div
                v-if="isMixedGroup(group) || group.conflicts.length > 1"
                class="flex items-center gap-3"
              >
                <span
                  v-if="isMixedGroup(group)"
                  class="inline-flex items-center gap-1.5 text-[11.5px] font-medium text-[var(--warning)]"
                >
                  <span class="h-1.5 w-1.5 rounded-full bg-[var(--warning)]" aria-hidden="true" />
                  Trộn {{ group.selectedLocalCount }}·{{ group.selectedRemoteCount }}
                </span>

                <div v-if="group.conflicts.length > 1" class="flex items-center gap-1 text-[11px]">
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
            <div v-if="group.preview" class="p-3.5">
              <div
                class="grid grid-cols-1 gap-3"
                :class="isMixedGroup(group) ? 'sm:grid-cols-3' : 'sm:grid-cols-2'"
              >
                <!-- Local preview card -->
                <button
                  type="button"
                  class="flex h-full cursor-pointer flex-col gap-2.5 rounded-xl border p-2.5 text-left transition focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--text-primary)] disabled:cursor-not-allowed"
                  :class="
                    group.selectedRemoteCount === 0
                      ? 'border-[var(--text-primary)] bg-[var(--bg-elevated)] shadow-[0_1px_4px_rgba(9,9,11,0.08)]'
                      : group.selectedLocalCount > 0
                        ? 'border-[var(--border-strong)] bg-[var(--bg-elevated)] hover:border-[var(--text-primary)]/70'
                        : 'border-[var(--border-default)] bg-[var(--bg-surface)]/45 opacity-65 hover:border-[var(--border-strong)] hover:opacity-100'
                  "
                  :disabled="!canEdit || resolving"
                  @click="selectGroup(group, 'keep_local')"
                >
                  <div class="flex items-center justify-between gap-2 px-0.5">
                    <span
                      class="truncate text-[12px] font-medium"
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
                    :deleted="group.preview.localDeleted"
                    :scale-ref-width="group.preview.scaleRefWidth"
                    :scale-ref-height="group.preview.scaleRefHeight"
                    :show-coords="group.preview.showCoords"
                  />
                </button>

                <!-- Remote preview card -->
                <button
                  type="button"
                  class="flex h-full cursor-pointer flex-col gap-2.5 rounded-xl border p-2.5 text-left transition focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--accent-primary)] disabled:cursor-not-allowed"
                  :class="
                    group.selectedLocalCount === 0
                      ? 'border-[var(--accent-primary)] bg-[var(--bg-elevated)] shadow-[0_1px_4px_rgba(37,99,235,0.14)]'
                      : group.selectedRemoteCount > 0
                        ? 'border-[var(--border-strong)] bg-[var(--bg-elevated)] hover:border-[var(--accent-primary)]/70'
                        : 'border-[var(--border-default)] bg-[var(--bg-surface)]/45 opacity-65 hover:border-[var(--border-strong)] hover:opacity-100'
                  "
                  :disabled="!canEdit || resolving"
                  @click="selectGroup(group, 'keep_remote')"
                >
                  <div class="flex items-center justify-between gap-2 px-0.5">
                    <span
                      class="truncate text-[12px] font-medium"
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
                          ? 'bg-[var(--accent-primary)] text-white'
                          : 'border border-[var(--border-strong)] bg-[var(--bg-elevated)]'
                      "
                      aria-hidden="true"
                    >
                      <Check v-if="group.selectedLocalCount === 0" class="h-2.5 w-2.5 stroke-[3]" />
                    </span>
                  </div>

                  <ConflictNodePreview
                    :node="group.preview.remoteNode"
                    :deleted="group.preview.remoteDeleted"
                    :scale-ref-width="group.preview.scaleRefWidth"
                    :scale-ref-height="group.preview.scaleRefHeight"
                    :show-coords="group.preview.showCoords"
                  />
                </button>

                <!-- Hybrid live preview when mixed -->
                <div
                  v-if="isMixedGroup(group)"
                  class="flex flex-col gap-2.5 rounded-xl border border-[var(--warning)]/40 bg-[var(--warning-soft)]/35 p-2.5 text-left"
                >
                  <div class="flex items-center justify-between gap-2 px-0.5">
                    <span class="text-[12px] font-medium text-[var(--text-primary)]">
                      Kết quả hợp nhất
                    </span>
                    <span class="text-[10.5px] font-medium text-[var(--warning)]">Đang trộn</span>
                  </div>
                  <ConflictNodePreview
                    :node="group.preview.mergedNode"
                    :deleted="group.preview.mergedDeleted"
                    :scale-ref-width="group.preview.scaleRefWidth"
                    :scale-ref-height="group.preview.scaleRefHeight"
                    :show-coords="group.preview.showCoords"
                  />
                </div>
              </div>
            </div>

            <!-- Field diff rows (hidden when already unified into single delete preview) -->
            <div
              v-if="!isSingleDeleteConflict(group)"
              class="divide-y divide-[var(--border-default)]/70"
              :class="group.preview ? 'border-t border-[var(--border-default)]/75' : ''"
            >
              <div
                v-for="conflict in group.conflicts"
                :key="conflict.id"
                class="grid grid-cols-1 gap-2.5 px-4 py-3 md:grid-cols-[156px_1fr] md:items-start"
              >
                <!-- Field column -->
                <div class="flex items-center gap-2 md:pt-2.5">
                  <Palette
                    v-if="getFieldMeta(conflict).category === 'style'"
                    class="h-3.5 w-3.5 shrink-0 text-[var(--text-secondary)]"
                    aria-hidden="true"
                  />
                  <Type
                    v-else-if="getFieldMeta(conflict).category === 'text'"
                    class="h-3.5 w-3.5 shrink-0 text-[var(--text-secondary)]"
                    aria-hidden="true"
                  />
                  <Move
                    v-else-if="getFieldMeta(conflict).category === 'layout'"
                    class="h-3.5 w-3.5 shrink-0 text-[var(--text-secondary)]"
                    aria-hidden="true"
                  />
                  <Trash2
                    v-else-if="getFieldMeta(conflict).category === 'delete'"
                    class="h-3.5 w-3.5 shrink-0 text-[var(--danger)]/85"
                    aria-hidden="true"
                  />
                  <SlidersHorizontal
                    v-else
                    class="h-3.5 w-3.5 shrink-0 text-[var(--text-secondary)]"
                    aria-hidden="true"
                  />
                  <p class="truncate text-[12.5px] font-medium text-[var(--text-primary)]">
                    {{ getFieldMeta(conflict).label }}
                  </p>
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
                              : 'bg-[var(--accent-primary)] text-white'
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
            <span>{{
              conflicts.length > 1 ? `Áp dụng lựa chọn (${conflicts.length})` : "Áp dụng lựa chọn"
            }}</span>
          </button>
        </footer>
      </div>
    </div>
  </Teleport>
</template>
