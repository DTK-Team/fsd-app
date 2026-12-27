import type { ShapeNode } from "@drawteam/contract";
import { endPoints, indexByRef, isConnector, resolveGeometry } from "../canvas/connector";
import { nodeBounds, type Bounds } from "../canvas/frame";
import { buildHierarchy, clipAreas, visibleArea, type Unit } from "../canvas/hierarchy";
import { isSheetMarker } from "../canvas/sheets";

export type ExportScope = "all" | "selection" | "frames";
export type ExportScale = 1 | 2 | 3;
export type ExportBackground = "white" | "transparent";

export interface ExportRect {
  x: number;
  y: number;
  width: number;
  height: number;
}

export interface ExportFrameOption {
  id: string;
  label: string;
  width: number;
  height: number;
  node: ShapeNode;
}

export interface ExportTarget {
  id: string;
  filename: string;
  rect: ExportRect;
  /** `null` = render tất cả khối đang hiển thị trong vùng cắt; ngược lại chỉ render tập ID này. */
  includeNodeIds: ReadonlySet<string> | null;
}

export interface ResolveExportTargetsInput {
  scope: ExportScope;
  nodes: readonly ShapeNode[];
  selectedIds: readonly string[];
  frameIds: readonly string[];
  boardTitle: string;
}

export interface ExportPixelSize {
  width: number;
  height: number;
  exceedsLimit: boolean;
}

export const EXPORT_PADDING_ALL = 24;
export const EXPORT_PADDING_SELECTION = 16;
export const FRAME_LABEL_HEADROOM = 22;
export const CONNECTOR_LABEL_MARGIN = 20;
export const MAX_EXPORT_CANVAS_SIDE = 12000;

const FORBIDDEN_FILENAME_RE = /[\\/:*?"<>|]/g;
const WINDOWS_RESERVED_RE = /^(con|prn|aux|nul|com[1-9]|lpt[1-9])$/i;

function stripControlChars(value: string): string {
  let out = "";
  for (let i = 0; i < value.length; i += 1) {
    const code = value.charCodeAt(i);
    if (code >= 32 && code !== 0x7f) {
      out += value[i];
    }
  }
  return out;
}

export function sanitizeExportBaseName(raw: string, fallback = "export"): string {
  const withoutExt = stripControlChars(raw)
    .trim()
    .replace(/\.(png|fsd)$/i, "")
    .trim();
  let cleaned = withoutExt
    .replace(FORBIDDEN_FILENAME_RE, "_")
    .replace(/[. ]+$/g, "")
    .trim();
  if (!cleaned || cleaned === "." || cleaned === "..") {
    cleaned = fallback;
  }
  const stem = cleaned.split(".")[0] ?? cleaned;
  if (WINDOWS_RESERVED_RE.test(stem)) {
    cleaned = `${cleaned}_`;
  }
  return cleaned;
}

export function sanitizeExportFilename(raw: string, fallback = "export"): string {
  return `${sanitizeExportBaseName(raw, fallback)}.png`;
}

export function deduplicateExportFilenames(filenames: readonly string[]): string[] {
  const seen = new Map<string, number>();
  return filenames.map((filename) => {
    const extMatch = filename.match(/(\.[^.]+)$/);
    const ext = extMatch ? extMatch[1] : "";
    const base = ext ? filename.slice(0, -ext.length) : filename;
    const key = filename.toLowerCase();
    const count = seen.get(key) ?? 0;
    if (count === 0) {
      seen.set(key, 1);
      return filename;
    }
    let suffix = count + 1;
    let candidate = `${base} (${suffix})${ext}`;
    while (seen.has(candidate.toLowerCase())) {
      suffix += 1;
      candidate = `${base} (${suffix})${ext}`;
    }
    seen.set(key, suffix);
    seen.set(candidate.toLowerCase(), 1);
    return candidate;
  });
}

export function visibleExportNodes(nodes: readonly ShapeNode[]): ShapeNode[] {
  return nodes.filter((node) => node.visible !== false && !isSheetMarker(node.id));
}

export function listExportableFrames(nodes: readonly ShapeNode[]): ExportFrameOption[] {
  const visible = visibleExportNodes(nodes)
    .filter((node) => node.kind === "frame")
    .sort((a, b) => a.zIndex - b.zIndex);

  return visible.map((node, index) => ({
    id: node.id,
    label: node.name?.trim() || `Frame #${index + 1}`,
    width: Math.max(1, Math.round(node.width)),
    height: Math.max(1, Math.round(node.height)),
    node,
  }));
}

function collectDescendantNodes(unit: Unit, out: ShapeNode[]): void {
  for (const child of unit.children) {
    for (const node of child.nodes) {
      out.push(node);
    }
    collectDescendantNodes(child, out);
  }
}

function intersectBounds(a: Bounds, b: Bounds): Bounds | null {
  const left = Math.max(a.left, b.left);
  const top = Math.max(a.top, b.top);
  const right = Math.min(a.right, b.right);
  const bottom = Math.min(a.bottom, b.bottom);
  if (left >= right || top >= bottom) return null;
  return { left, top, right, bottom };
}

function resolveNodeExportBounds(
  node: ShapeNode,
  refIndex: Map<string, ShapeNode[]>,
  clips: Map<string, ReturnType<typeof clipAreas> extends Map<string, infer V> ? V : never>
): Bounds | null {
  if (isConnector(node)) {
    const geom = resolveGeometry(node, refIndex);
    const ends = endPoints(geom);
    return {
      left: Math.min(ends.from.x, ends.to.x) - CONNECTOR_LABEL_MARGIN,
      top: Math.min(ends.from.y, ends.to.y) - CONNECTOR_LABEL_MARGIN,
      right: Math.max(ends.from.x, ends.to.x) + CONNECTOR_LABEL_MARGIN,
      bottom: Math.max(ends.from.y, ends.to.y) + CONNECTOR_LABEL_MARGIN,
    };
  }

  let b = nodeBounds(node);
  const nodeClips = clips.get(node.id);
  if (nodeClips && nodeClips.length > 0) {
    const clip = visibleArea(nodeClips, null);
    if (!clip) return null;
    const clipped = intersectBounds(b, clip);
    if (!clipped) return null;
    b = clipped;
  }

  if (node.kind === "frame") {
    return { ...b, top: b.top - FRAME_LABEL_HEADROOM };
  }
  return b;
}

function computeRectForNodes(
  nodes: readonly ShapeNode[],
  allVisible: readonly ShapeNode[],
  padding: number
): ExportRect | null {
  if (nodes.length === 0) return null;
  const hierarchy = buildHierarchy(allVisible);
  const clips = clipAreas(hierarchy);
  const refIndex = indexByRef(allVisible);

  let left = Infinity;
  let top = Infinity;
  let right = -Infinity;
  let bottom = -Infinity;

  for (const node of nodes) {
    const b = resolveNodeExportBounds(node, refIndex, clips);
    if (!b) continue;
    if (b.left < left) left = b.left;
    if (b.top < top) top = b.top;
    if (b.right > right) right = b.right;
    if (b.bottom > bottom) bottom = b.bottom;
  }

  if (!Number.isFinite(left)) return null;
  return {
    x: Math.floor(left - padding),
    y: Math.floor(top - padding),
    width: Math.max(1, Math.ceil(right - left + padding * 2)),
    height: Math.max(1, Math.ceil(bottom - top + padding * 2)),
  };
}

export function resolveExportTargets(input: ResolveExportTargetsInput): ExportTarget[] {
  const visible = visibleExportNodes(input.nodes);
  const boardBase = sanitizeExportBaseName(input.boardTitle, "board");

  if (input.scope === "all") {
    const rect = computeRectForNodes(visible, visible, EXPORT_PADDING_ALL);
    if (!rect) return [];
    return [
      {
        id: "all",
        filename: `${boardBase}.png`,
        rect,
        includeNodeIds: null,
      },
    ];
  }

  if (input.scope === "selection") {
    const selectedSet = new Set(input.selectedIds);
    const chosen = visible.filter((node) => selectedSet.has(node.id));
    if (chosen.length === 0) return [];

    const hierarchy = buildHierarchy(visible);
    const unitByNodeId = new Map<string, Unit>();
    for (const unit of hierarchy.values()) {
      for (const n of unit.nodes) {
        unitByNodeId.set(n.id, unit);
      }
    }

    const includedIds = new Set<string>();
    const includedNodes: ShapeNode[] = [];
    const addNode = (node: ShapeNode) => {
      if (includedIds.has(node.id)) return;
      includedIds.add(node.id);
      includedNodes.push(node);
    };

    for (const node of chosen) {
      addNode(node);
      if (node.kind === "frame") {
        const unit = unitByNodeId.get(node.id);
        if (!unit) continue;
        const descendants: ShapeNode[] = [];
        collectDescendantNodes(unit, descendants);
        // Chỉ tự gom toàn bộ con trong Frame (kể cả con bị clip/locked) khi người dùng không chọn cụ thể con nào bên trong.
        const hasExplicitChildSelected = descendants.some((child) => selectedSet.has(child.id));
        if (!hasExplicitChildSelected) {
          for (const child of descendants) {
            addNode(child);
          }
        }
      }
    }

    const rect = computeRectForNodes(includedNodes, visible, EXPORT_PADDING_SELECTION);
    if (!rect) return [];

    const firstLabel =
      chosen.length === 1 && chosen[0].kind === "frame" && chosen[0].name?.trim()
        ? chosen[0].name.trim()
        : `${boardBase}-selection`;

    return [
      {
        id: "selection",
        filename: sanitizeExportFilename(firstLabel, "selection"),
        rect,
        includeNodeIds: includedIds,
      },
    ];
  }

  // scope === "frames": xuất từng Frame thành ảnh PNG riêng, cắt đúng hộp bao thực tế (có tính góc xoay)
  const frameIdSet = new Set(input.frameIds);
  const selectedFrames = listExportableFrames(visible).filter((f) => frameIdSet.has(f.id));
  if (selectedFrames.length === 0) return [];

  const rawFilenames = selectedFrames.map((f, idx) =>
    sanitizeExportFilename(f.label, `frame-${idx + 1}`)
  );
  const deduped = deduplicateExportFilenames(rawFilenames);

  return selectedFrames.map((frame, index) => {
    const b = nodeBounds(frame.node);
    return {
      id: frame.id,
      filename: deduped[index],
      rect: {
        x: Math.floor(b.left),
        y: Math.floor(b.top),
        width: Math.max(1, Math.ceil(b.right - b.left)),
        height: Math.max(1, Math.ceil(b.bottom - b.top)),
      },
      includeNodeIds: null,
    };
  });
}

export function estimateExportPixelSize(rect: ExportRect, scale: ExportScale): ExportPixelSize {
  const width = Math.max(1, Math.round(rect.width * scale));
  const height = Math.max(1, Math.round(rect.height * scale));
  return {
    width,
    height,
    exceedsLimit: width > MAX_EXPORT_CANVAS_SIDE || height > MAX_EXPORT_CANVAS_SIDE,
  };
}
