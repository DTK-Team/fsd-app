<script setup lang="ts">
import { computed, reactive, watch } from "vue";
import {
  AlertTriangle,
  Check,
  GitMerge,
  Layers,
  Loader2,
  Move,
  Palette,
  SlidersHorizontal,
  Trash2,
  Type,
  Users,
} from "lucide-vue-next";
import type { ConflictResolutionEntry, NodeConflict, ShapeNode } from "@drawteam/contract";
import type { RoomPeerPresence } from "../../adapters/backendAdapter";
import ConflictNodePreview from "./ConflictNodePreview.vue";

type ResolutionChoice = "keep_local" | "keep_remote";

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

const onlineEditorNames = computed<string[]>(() => {
  const seen = new Set<string>();
  const names: string[] = [];
  for (const peer of props.onlineEditors) {
    if (seen.has(peer.peerId)) continue;
    seen.add(peer.peerId);
    const raw = peer.displayName?.trim();
    if (peer.peerId === "local") {
      names.push(raw && raw !== "You" ? `${raw} (Bạn)` : "Bạn");
    } else if (raw) {
      names.push(raw);
    }
  }
  return names;
});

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
  try {
    return JSON.stringify(val);
  } catch {
    return String(val);
  }
}

function summarizeNodeObject(node: Record<string, unknown>): {
  kindLabel: string;
  text: string | null;
  coords: string | null;
  fill: string | null;
} {
  const kindRaw = typeof node.kind === "string" ? node.kind : "";
  const kindLabel = ENUM_LABELS[kindRaw] ?? (kindRaw || "Khối");
  const text = typeof node.text === "string" && node.text.trim() ? node.text.trim() : null;
  const x = typeof node.x === "number" ? Math.round(node.x) : null;
  const y = typeof node.y === "number" ? Math.round(node.y) : null;
  const w = typeof node.width === "number" ? Math.round(node.width) : null;
  const h = typeof node.height === "number" ? Math.round(node.height) : null;
  const parts: string[] = [];
  if (x !== null && y !== null) parts.push(`(${x}, ${y})`);
  if (w !== null && h !== null) parts.push(`${w}×${h}px`);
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
    coords: parts.length > 0 ? parts.join(" · ") : null,
    fill,
  };
}

function formatRawJson(val: unknown): string {
  try {
    return JSON.stringify(val, null, 2);
  } catch {
    return String(val);
  }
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
  rawJson: string | null;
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
      rawJson: nodeSummary ? formatRawJson(value) : null,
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
</script>

<template>
  <Teleport to="body">
    <div
      v-if="open"
      class="fixed inset-0 z-50 flex items-center justify-center bg-black/40 p-4 backdrop-blur-[2px]"
      role="dialog"
      aria-modal="true"
      aria-labelledby="merge-diff-title"
      aria-describedby="merge-diff-desc"
    >
      <div
        class="flex max-h-[86vh] w-full max-w-[860px] flex-col overflow-hidden rounded-2xl border border-[var(--border-default)] bg-[var(--bg-elevated)] text-[var(--text-primary)] shadow-[0_24px_60px_-16px_rgba(9,9,11,0.32)]"
      >
        <!-- Header -->
        <header class="border-b border-[var(--border-default)] px-6 py-4">
          <div class="flex items-start gap-3.5">
            <div
              class="flex h-10 w-10 shrink-0 items-center justify-center rounded-xl border border-[var(--warning)]/25 bg-[var(--warning-soft)] text-[var(--warning)]"
            >
              <GitMerge class="h-5 w-5" aria-hidden="true" />
            </div>
            <div class="min-w-0 flex-1">
              <div class="flex flex-wrap items-center gap-2">
                <h2
                  id="merge-diff-title"
                  class="text-[16px] leading-6 font-bold tracking-[-0.015em]"
                >
                  Xung đột khi hợp nhất
                </h2>
                <span
                  class="inline-flex items-center rounded-full border border-[var(--warning)]/30 bg-[var(--warning-soft)] px-2.5 py-0.5 text-[11px] font-semibold text-[var(--warning)]"
                >
                  {{ conflicts.length }} thay đổi · {{ groupedConflicts.length }} khối
                </span>
              </div>
              <p
                id="merge-diff-desc"
                class="mt-1 text-[12.5px] leading-relaxed text-[var(--text-secondary)]"
              >
                Hai máy cùng sửa một thuộc tính khi tách kết nối. Chọn phiên bản muốn giữ cho từng
                mục để tiếp tục chỉnh sửa.
              </p>
            </div>
          </div>

          <!-- Online editors coordination strip -->
          <div
            v-if="onlineEditorNames.length > 1"
            class="mt-3 flex items-center gap-2 rounded-xl border border-[var(--accent-primary)]/20 bg-[var(--accent-soft)]/70 px-3 py-2 text-[12px] text-[var(--text-primary)]"
          >
            <Users class="h-3.5 w-3.5 shrink-0 text-[var(--accent-primary)]" aria-hidden="true" />
            <p class="min-w-0 leading-snug">
              <span class="font-medium">Đang online cùng phòng:</span>
              <span class="ml-1 font-semibold">{{ onlineEditorNames.join(", ") }}</span>
              <span class="text-[var(--text-secondary)]">
                — chỉ cần 1 người bấm Áp dụng, các máy còn lại sẽ tự đồng bộ và đóng bảng này.
              </span>
            </p>
          </div>

          <!-- Bulk toolbar -->
          <div
            class="mt-4 flex flex-wrap items-center justify-between gap-2 rounded-xl border border-[var(--border-default)] bg-[var(--bg-surface)] px-3 py-2"
          >
            <div class="flex flex-wrap items-center gap-3 text-[12px]">
              <span class="inline-flex items-center gap-1.5 font-medium text-[var(--text-primary)]">
                <span class="h-2 w-2 rounded-full bg-[var(--success)]" aria-hidden="true" />
                Của bạn: <strong>{{ localCount }}</strong>
              </span>
              <span class="inline-flex items-center gap-1.5 font-medium text-[var(--text-primary)]">
                <span class="h-2 w-2 rounded-full bg-[var(--accent-primary)]" aria-hidden="true" />
                Từ nhóm: <strong>{{ remoteCount }}</strong>
              </span>
            </div>

            <div class="flex items-center gap-1.5">
              <button
                type="button"
                class="cursor-pointer rounded-lg border px-2.5 py-1 text-[11.5px] font-medium transition disabled:cursor-not-allowed disabled:opacity-50"
                :class="
                  remoteCount === 0
                    ? 'border-[var(--success)]/40 bg-[var(--success-soft)] text-[var(--success)]'
                    : 'border-[var(--border-default)] bg-[var(--bg-elevated)] text-[var(--text-secondary)] hover:border-[var(--border-strong)] hover:text-[var(--text-primary)]'
                "
                :disabled="!canEdit || resolving"
                @click="selectAll('keep_local')"
              >
                Giữ hết của bạn
              </button>
              <button
                type="button"
                class="cursor-pointer rounded-lg border px-2.5 py-1 text-[11.5px] font-medium transition disabled:cursor-not-allowed disabled:opacity-50"
                :class="
                  localCount === 0
                    ? 'border-[var(--accent-primary)]/40 bg-[var(--accent-soft)] text-[var(--accent-primary)]'
                    : 'border-[var(--border-default)] bg-[var(--bg-elevated)] text-[var(--text-secondary)] hover:border-[var(--border-strong)] hover:text-[var(--text-primary)]'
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
        <div class="flex-1 space-y-3 overflow-y-auto bg-[var(--bg-surface)]/55 px-6 py-4">
          <div
            v-if="error"
            class="flex items-start gap-2 rounded-xl border border-[var(--danger)]/30 bg-[var(--danger-soft)] px-3.5 py-2.5 text-[12.5px] text-[var(--danger)]"
          >
            <AlertTriangle class="mt-0.5 h-4 w-4 shrink-0" aria-hidden="true" />
            <span>{{ error }}</span>
          </div>

          <div
            v-if="!canEdit"
            class="rounded-xl border border-[var(--warning)]/30 bg-[var(--warning-soft)] px-3.5 py-2.5 text-[12.5px] text-[var(--warning)]"
          >
            Bạn đang ở quyền <strong>Chỉ xem</strong> nên không thể ghi đè xung đột của phòng.
          </div>

          <!-- Grouped by Node -->
          <section
            v-for="group in groupedConflicts"
            :key="group.key"
            class="overflow-hidden rounded-xl border border-[var(--border-default)] bg-[var(--bg-elevated)] shadow-[0_1px_2px_rgba(9,9,11,0.04)]"
          >
            <header
              class="flex flex-wrap items-center justify-between gap-2 border-b border-[var(--border-default)] bg-[var(--bg-surface)] px-4 py-2.5"
            >
              <div class="flex min-w-0 items-center gap-2">
                <Layers class="h-3.5 w-3.5 shrink-0 text-[var(--text-secondary)]" />
                <h3 class="truncate text-[13px] font-semibold text-[var(--text-primary)]">
                  {{ group.nodeName }}
                </h3>
                <span
                  v-if="group.tabLabel"
                  class="shrink-0 rounded-md border border-[var(--border-default)] bg-[var(--bg-elevated)] px-1.5 py-0.5 text-[10.5px] font-medium text-[var(--text-secondary)]"
                >
                  {{ group.tabLabel }}
                </span>
                <span
                  class="shrink-0 rounded-full bg-[var(--border-default)]/70 px-2 py-0.5 text-[10.5px] font-semibold text-[var(--text-secondary)]"
                >
                  {{ group.conflicts.length }} mục
                </span>
                <span
                  class="shrink-0 rounded-full px-2 py-0.5 text-[10.5px] font-semibold"
                  :class="
                    group.selectedRemoteCount === 0
                      ? 'bg-[var(--success)] text-white'
                      : group.selectedLocalCount === 0
                        ? 'bg-[var(--accent-primary)] text-white'
                        : 'border border-[var(--warning)]/40 bg-[var(--warning-soft)] text-[var(--warning)]'
                  "
                >
                  {{
                    group.selectedRemoteCount === 0
                      ? "Đang giữ: Của bạn"
                      : group.selectedLocalCount === 0
                        ? "Đang giữ: Từ nhóm"
                        : `Đang trộn: ${group.selectedLocalCount} bạn · ${group.selectedRemoteCount} nhóm`
                  }}
                </span>
              </div>

              <div v-if="group.conflicts.length > 1" class="flex items-center gap-1">
                <button
                  type="button"
                  class="cursor-pointer rounded-md px-2 py-0.5 text-[11px] font-medium transition disabled:cursor-not-allowed disabled:opacity-50"
                  :class="
                    group.selectedRemoteCount === 0
                      ? 'bg-[var(--success-soft)] text-[var(--success)]'
                      : 'text-[var(--text-secondary)] hover:bg-[var(--bg-elevated)] hover:text-[var(--text-primary)]'
                  "
                  :disabled="!canEdit || resolving"
                  @click="selectGroup(group, 'keep_local')"
                >
                  Giữ khối này
                </button>
                <span class="text-[var(--border-strong)]" aria-hidden="true">·</span>
                <button
                  type="button"
                  class="cursor-pointer rounded-md px-2 py-0.5 text-[11px] font-medium transition disabled:cursor-not-allowed disabled:opacity-50"
                  :class="
                    group.selectedLocalCount === 0
                      ? 'bg-[var(--accent-soft)] text-[var(--accent-primary)]'
                      : 'text-[var(--text-secondary)] hover:bg-[var(--bg-elevated)] hover:text-[var(--text-primary)]'
                  "
                  :disabled="!canEdit || resolving"
                  @click="selectGroup(group, 'keep_remote')"
                >
                  Lấy từ nhóm
                </button>
              </div>
            </header>

            <!-- Visual side-by-side component comparison -->
            <div
              v-if="group.preview"
              class="border-b border-[var(--border-default)] bg-[var(--bg-surface)]/45 px-4 py-3"
            >
              <div
                class="grid grid-cols-1 gap-2.5"
                :class="
                  group.selectedLocalCount > 0 && group.selectedRemoteCount > 0
                    ? 'sm:grid-cols-3'
                    : 'sm:grid-cols-2'
                "
              >
                <button
                  type="button"
                  class="flex cursor-pointer flex-col gap-2 rounded-xl p-2.5 text-left transition focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--success)] disabled:cursor-not-allowed"
                  :class="
                    group.selectedRemoteCount === 0
                      ? 'border-2 border-[var(--success)] bg-[var(--success-soft)] shadow-[0_2px_10px_-4px_rgba(22,163,74,0.35)]'
                      : group.selectedLocalCount > 0
                        ? 'border border-[var(--border-strong)] bg-[var(--bg-elevated)] hover:border-[var(--success)]/70'
                        : 'border-2 border-dashed border-[var(--border-strong)] bg-[var(--bg-elevated)]/60 opacity-60 hover:opacity-95'
                  "
                  :disabled="!canEdit || resolving"
                  @click="selectGroup(group, 'keep_local')"
                >
                  <div class="flex items-center justify-between gap-2">
                    <span
                      class="text-[11.5px] font-semibold"
                      :class="
                        group.selectedRemoteCount === 0
                          ? 'text-[var(--success)]'
                          : 'text-[var(--text-secondary)]'
                      "
                    >
                      Bản của bạn
                    </span>
                    <span
                      v-if="group.selectedRemoteCount === 0"
                      class="inline-flex items-center gap-1 rounded-full bg-[var(--success)] px-2 py-0.5 text-[10px] font-semibold text-white"
                    >
                      <Check class="h-2.5 w-2.5 stroke-[3]" />
                      Đang chọn
                    </span>
                    <span
                      v-else-if="group.selectedLocalCount === 0"
                      class="text-[10px] font-medium text-[var(--text-secondary)]"
                    >
                      Bỏ qua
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

                <button
                  type="button"
                  class="flex cursor-pointer flex-col gap-2 rounded-xl p-2.5 text-left transition focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--accent-primary)] disabled:cursor-not-allowed"
                  :class="
                    group.selectedLocalCount === 0
                      ? 'border-2 border-[var(--accent-primary)] bg-[var(--accent-soft)] shadow-[0_2px_10px_-4px_rgba(37,99,235,0.35)]'
                      : group.selectedRemoteCount > 0
                        ? 'border border-[var(--border-strong)] bg-[var(--bg-elevated)] hover:border-[var(--accent-primary)]/70'
                        : 'border-2 border-dashed border-[var(--border-strong)] bg-[var(--bg-elevated)]/60 opacity-60 hover:opacity-95'
                  "
                  :disabled="!canEdit || resolving"
                  @click="selectGroup(group, 'keep_remote')"
                >
                  <div class="flex items-center justify-between gap-2">
                    <span
                      class="text-[11.5px] font-semibold"
                      :class="
                        group.selectedLocalCount === 0
                          ? 'text-[var(--accent-primary)]'
                          : 'text-[var(--text-secondary)]'
                      "
                    >
                      Bản từ nhóm
                    </span>
                    <span
                      v-if="group.selectedLocalCount === 0"
                      class="inline-flex items-center gap-1 rounded-full bg-[var(--accent-primary)] px-2 py-0.5 text-[10px] font-semibold text-white"
                    >
                      <Check class="h-2.5 w-2.5 stroke-[3]" />
                      Đang chọn
                    </span>
                    <span
                      v-else-if="group.selectedRemoteCount === 0"
                      class="text-[10px] font-medium text-[var(--text-secondary)]"
                    >
                      Bỏ qua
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
                  v-if="group.selectedLocalCount > 0 && group.selectedRemoteCount > 0"
                  class="flex flex-col gap-2 rounded-xl border-2 border-[var(--warning)] bg-[var(--warning-soft)] p-2.5 text-left"
                >
                  <div class="flex items-center justify-between gap-2">
                    <span class="text-[11.5px] font-semibold text-[var(--warning)]">
                      Kết quả sau hợp nhất
                    </span>
                    <span
                      class="inline-flex items-center gap-1 rounded-full bg-[var(--warning)] px-2 py-0.5 text-[10px] font-semibold text-white"
                    >
                      Đang trộn
                    </span>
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

            <!-- Field diff rows -->
            <div class="divide-y divide-[var(--border-default)]">
              <div
                v-for="conflict in group.conflicts"
                :key="conflict.id"
                class="grid grid-cols-1 gap-2.5 px-4 py-3 md:grid-cols-[180px_1fr] md:items-start"
              >
                <!-- Field column -->
                <div class="flex items-start gap-2 md:pt-1.5">
                  <div
                    class="mt-0.5 flex h-6 w-6 shrink-0 items-center justify-center rounded-md border border-[var(--border-default)] bg-[var(--bg-surface)] text-[var(--text-secondary)]"
                  >
                    <Palette
                      v-if="getFieldMeta(conflict).category === 'style'"
                      class="h-3.5 w-3.5"
                    />
                    <Type
                      v-else-if="getFieldMeta(conflict).category === 'text'"
                      class="h-3.5 w-3.5"
                    />
                    <Move
                      v-else-if="getFieldMeta(conflict).category === 'layout'"
                      class="h-3.5 w-3.5"
                    />
                    <Trash2
                      v-else-if="getFieldMeta(conflict).category === 'delete'"
                      class="h-3.5 w-3.5 text-[var(--danger)]"
                    />
                    <SlidersHorizontal v-else class="h-3.5 w-3.5" />
                  </div>
                  <div class="min-w-0">
                    <p
                      class="truncate text-[12.5px] font-semibold text-[var(--text-primary)]"
                      :title="conflict.field"
                    >
                      {{ getFieldMeta(conflict).label }}
                    </p>
                    <p class="font-mono text-[10.5px] text-[var(--text-secondary)]">
                      {{ conflict.kind === "field_modified" ? conflict.field : "xóa / chỉnh sửa" }}
                    </p>
                  </div>
                </div>

                <!-- Choice buttons -->
                <div
                  class="grid grid-cols-1 gap-2.5 sm:grid-cols-2"
                  role="radiogroup"
                  :aria-label="`${group.nodeName} - ${getFieldMeta(conflict).label}`"
                >
                  <div
                    v-for="side in getSideOptions(conflict)"
                    :key="side.choice"
                    class="flex flex-col gap-1.5"
                  >
                    <button
                      type="button"
                      role="radio"
                      :aria-checked="isChoiceSelected(conflict.id, side.choice)"
                      class="group flex h-full cursor-pointer flex-col gap-1.5 rounded-lg px-3 py-2 text-left transition focus-visible:outline-none focus-visible:ring-2 disabled:cursor-not-allowed disabled:opacity-60"
                      :class="
                        isChoiceSelected(conflict.id, side.choice)
                          ? side.choice === 'keep_local'
                            ? 'border-2 border-[var(--success)] bg-[var(--success-soft)] focus-visible:ring-[var(--success)]'
                            : 'border-2 border-[var(--accent-primary)] bg-[var(--accent-soft)] focus-visible:ring-[var(--accent-primary)]'
                          : 'border-2 border-dashed border-[var(--border-strong)] bg-[var(--bg-surface)]/40 opacity-60 hover:opacity-95 focus-visible:ring-[var(--border-strong)]'
                      "
                      :disabled="!canEdit || resolving"
                      @click="setChoice(conflict.id, side.choice)"
                    >
                      <div class="flex items-center justify-between gap-2">
                        <span
                          class="text-[11px] font-semibold"
                          :class="
                            isChoiceSelected(conflict.id, side.choice)
                              ? side.choice === 'keep_local'
                                ? 'text-[var(--success)]'
                                : 'text-[var(--accent-primary)]'
                              : 'text-[var(--text-secondary)]'
                          "
                        >
                          {{ side.label }}
                        </span>
                        <span
                          v-if="isChoiceSelected(conflict.id, side.choice)"
                          class="inline-flex items-center gap-1 rounded-full px-1.5 py-0.5 text-[10px] font-semibold text-white"
                          :class="
                            side.choice === 'keep_local'
                              ? 'bg-[var(--success)]'
                              : 'bg-[var(--accent-primary)]'
                          "
                        >
                          <Check class="h-2.5 w-2.5 stroke-[3]" />
                          Đang chọn
                        </span>
                        <span v-else class="text-[10px] font-medium text-[var(--text-secondary)]">
                          Bỏ qua
                        </span>
                      </div>

                      <!-- Color value -->
                      <div
                        v-if="side.isColor"
                        class="flex items-center gap-2 rounded-md border border-[var(--border-default)] bg-[var(--bg-elevated)] px-2 py-1.5"
                      >
                        <span
                          class="h-5 w-5 shrink-0 rounded border border-[var(--border-strong)] shadow-inner"
                          :style="{ backgroundColor: String(side.value) }"
                        />
                        <span class="font-mono text-[12px] font-medium text-[var(--text-primary)]">
                          {{ String(side.value).toUpperCase() }}
                        </span>
                      </div>

                      <!-- Deleted / Node summary -->
                      <div
                        v-else-if="side.isDeleteConflict"
                        class="rounded-md border border-[var(--border-default)] bg-[var(--bg-elevated)] px-2.5 py-2 text-[12px]"
                      >
                        <div
                          v-if="!side.nodeSummary"
                          class="inline-flex items-center gap-1.5 font-medium text-[var(--danger)]"
                        >
                          <Trash2 class="h-3.5 w-3.5" />
                          <span>Đã xóa khối này</span>
                        </div>
                        <template v-else>
                          <div
                            class="flex items-center gap-1.5 font-medium text-[var(--text-primary)]"
                          >
                            <span
                              v-if="side.nodeSummary.fill"
                              class="h-3 w-3 shrink-0 rounded-sm border border-[var(--border-strong)]"
                              :style="{ backgroundColor: side.nodeSummary.fill }"
                            />
                            <span>{{ side.nodeSummary.kindLabel }}</span>
                          </div>
                          <p
                            v-if="side.nodeSummary.text"
                            class="mt-0.5 truncate text-[11.5px] text-[var(--text-secondary)]"
                          >
                            “{{ side.nodeSummary.text }}”
                          </p>
                          <p
                            v-if="side.nodeSummary.coords"
                            class="mt-0.5 font-mono text-[10.5px] text-[var(--text-secondary)]"
                          >
                            {{ side.nodeSummary.coords }}
                          </p>
                        </template>
                      </div>

                      <!-- Scalar / Text value -->
                      <div
                        v-else
                        class="rounded-md border border-[var(--border-default)] bg-[var(--bg-elevated)] px-2.5 py-1.5 text-[12.5px] break-words text-[var(--text-primary)]"
                        :class="{ 'italic text-[var(--text-secondary)]': side.isEmptyScalar }"
                      >
                        {{ side.formattedValue }}
                      </div>
                    </button>

                    <details v-if="side.rawJson" class="px-1">
                      <summary
                        class="cursor-pointer text-[10.5px] font-medium text-[var(--text-secondary)] hover:text-[var(--text-primary)]"
                      >
                        Xem dữ liệu chi tiết
                      </summary>
                      <pre
                        class="mt-1 max-h-28 overflow-auto rounded border border-[var(--border-default)] bg-[var(--bg-surface)] p-1.5 font-mono text-[10px] text-[var(--text-secondary)]"
                        >{{ side.rawJson }}</pre>
                    </details>
                  </div>
                </div>
              </div>
            </div>
          </section>
        </div>

        <!-- Footer -->
        <footer
          class="flex flex-wrap items-center justify-between gap-3 border-t border-[var(--border-default)] bg-[var(--bg-elevated)] px-6 py-3.5"
        >
          <button
            type="button"
            title="Giữ kết quả tự động hội tụ theo CRDT mà không ghi đè thủ công"
            class="inline-flex cursor-pointer items-center gap-1.5 rounded-lg border border-[var(--border-default)] bg-[var(--bg-surface)] px-3.5 py-2 text-[12.5px] font-medium text-[var(--text-primary)] transition hover:border-[var(--border-strong)] hover:bg-[var(--bg-canvas)] disabled:cursor-not-allowed disabled:opacity-50"
            :disabled="!canEdit || resolving"
            @click="handleAutoMergeAll"
          >
            Tự động hợp nhất
          </button>

          <button
            type="button"
            class="inline-flex cursor-pointer items-center gap-2 rounded-lg bg-[var(--primary)] px-4 py-2 text-[12.5px] font-semibold text-[var(--primary-fg)] transition hover:opacity-90 disabled:cursor-not-allowed disabled:opacity-50"
            :disabled="!canEdit || resolving || !allSelected"
            @click="handleApplySelected"
          >
            <Loader2 v-if="resolving" class="h-3.5 w-3.5 animate-spin" />
            <span>Áp dụng lựa chọn ({{ conflicts.length }})</span>
          </button>
        </footer>
      </div>
    </div>
  </Teleport>
</template>
