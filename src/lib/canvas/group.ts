import type { ShapeNode, ShapeTransform } from "@fsd/contract";
import { isConnector } from "./connector";
import type { BoxBounds } from "./frame";
import { isFluid, layoutParts } from "./responsive";
import { scaleFontSize } from "./measureText";
import { MAX_LINE_THICKNESS } from "./tokens";
import { bodyOf, freedomOf, groupOf } from "./membership";

/** Khối có chữ/icon thực sự cần phóng/thu `fontSize` khi đổi cỡ khung (bỏ qua dây nối và hình trơn). */
export function canScaleNodeFont(node: ShapeNode): boolean {
  if (isConnector(node)) return false;
  if (node.kind === "rect") return Boolean(node.text?.trim());
  return (
    node.kind === "text" ||
    node.kind === "button" ||
    node.kind === "input" ||
    node.kind === "navbar"
  );
}

/** Tỉ lệ phóng cỡ chữ khi kéo giãn khung; kéo ngang đơn thuần (scaleY ≈ 1) giữ nguyên cỡ chữ. */
export function resizeFontFactor(scaleX: number, scaleY: number): number | null {
  if (!Number.isFinite(scaleX) || !Number.isFinite(scaleY) || scaleX <= 0 || scaleY <= 0) {
    return null;
  }
  if (Math.abs(scaleY - 1) <= 0.005) return null;
  return Math.abs(scaleX - 1) <= 0.005 ? scaleY : Math.min(scaleX, scaleY);
}

/** Tính cỡ chữ mới cho các phần có chữ/icon khi đổi cỡ component/nhóm từ `from` sang `to`. */
export function scalePartFontSizes(
  parts: readonly ShapeNode[],
  from: BoxBounds,
  to: BoxBounds
): Map<string, number> {
  const updates = new Map<string, number>();
  if (from.width <= 0 || from.height <= 0) return updates;
  const factor = resizeFontFactor(to.width / from.width, to.height / from.height);
  if (factor === null || Math.abs(factor - 1) <= 0.005) return updates;
  for (const node of parts) {
    if (!canScaleNodeFont(node)) continue;
    const next = scaleFontSize(node.style.fontSize, factor);
    if (next !== node.style.fontSize) updates.set(node.id, next);
  }
  return updates;
}

/** Vị trí mới của các phần khi khung chung của component đổi từ `from` sang `to`. */
export function scaleParts(
  parts: readonly ShapeNode[],
  from: BoxBounds,
  to: BoxBounds
): ShapeTransform[] {
  const sx = to.width / from.width;
  const sy = to.height / from.height;
  // Đường kẻ giữ nguyên bề dày, chỉ dài ra hay ngắn lại.
  const scaled = (size: number, scale: number) =>
    size <= MAX_LINE_THICKNESS ? size : Math.max(1, size * scale);
  return parts.map((node) => {
    const { id, rotation } = node;
    const x = to.left + (node.x - from.left) * sx;
    const y = to.top + (node.y - from.top) * sy;
    const radians = (rotation * Math.PI) / 180;
    const isSegment = isConnector(node) || node.height <= MAX_LINE_THICKNESS;
    if (rotation !== 0 && isSegment) {
      // Đường xiên: co giãn hai đầu rồi tính lại độ dài và góc.
      const dx = Math.cos(radians) * node.width * sx;
      const dy = Math.sin(radians) * node.width * sy;
      return {
        id,
        x,
        y,
        width: Math.hypot(dx, dy),
        height: node.height,
        rotation: (Math.atan2(dy, dx) * 180) / Math.PI,
      };
    }
    // Khối xoay ngang thì chiều rộng của nó nằm theo trục đứng của khung.
    const isSideways = Math.abs(Math.sin(radians)) > Math.SQRT1_2;
    return {
      id,
      x,
      y,
      width: scaled(node.width, isSideways ? sy : sx),
      height: scaled(node.height, isSideways ? sx : sy),
      rotation,
    };
  });
}

/** Đổi cỡ component: dàn lại nếu được, không thì co giãn đều cả hình lẫn cỡ chữ. */
export function resizeParts(parts: readonly ShapeNode[], from: BoxBounds, to: BoxBounds) {
  if (isFluid(parts)) {
    return { transforms: layoutParts(parts, from, to), fonts: new Map<string, number>() };
  }
  return { transforms: scaleParts(parts, from, to), fonts: scalePartFontSizes(parts, from, to) };
}

/** Xoay tất cả các phần quanh tâm chung `center` thêm `deltaDeg` độ. */
export function rotateParts(
  parts: readonly ShapeNode[],
  center: { x: number; y: number },
  deltaDeg: number
): ShapeTransform[] {
  const rad = (deltaDeg * Math.PI) / 180;
  const cos = Math.cos(rad);
  const sin = Math.sin(rad);
  return parts.map((node) => {
    const dx = node.x - center.x;
    const dy = node.y - center.y;
    return {
      id: node.id,
      x: center.x + dx * cos - dy * sin,
      y: center.y + dx * sin + dy * cos,
      width: node.width,
      height: node.height,
      rotation: ((Math.round(node.rotation + deltaDeg) % 360) + 360) % 360,
    };
  });
}

function partsByGroup(nodes: Iterable<ShapeNode>): Map<string, ShapeNode[]> {
  const groups = new Map<string, ShapeNode[]>();
  for (const node of nodes) {
    const group = groupOf(node);
    if (group) groups.set(group, [...(groups.get(group) ?? []), node]);
  }
  return groups;
}

/**
 * Mở rộng danh sách id: thêm mọi phần của cùng component ghép. Phần đã mở khóa thì đứng riêng, trừ
 * phần nền: kéo nền là kéo cả component.
 */
export function withGroupMembers(ids: readonly string[], nodes: Map<string, ShapeNode>): string[] {
  const groups = partsByGroup(nodes.values());
  const result = new Set(ids);
  for (const id of ids) {
    const node = nodes.get(id);
    const parts = node && groups.get(groupOf(node) ?? "");
    if (!node || !parts || (freedomOf(node) && bodyOf(parts) !== node)) continue;
    for (const part of parts) result.add(part.id);
  }
  return [...result];
}

/** Các component được chọn (kể cả khi chỉ chọn một phần đang khóa của nó), để vẽ khung chung. */
export function selectedGroups(ids: readonly string[], nodes: Map<string, ShapeNode>): string[][] {
  const selected = new Set(withGroupMembers(ids, nodes));
  return [...partsByGroup(nodes.values()).values()]
    .filter((parts) => parts.length > 1 && parts.every((part) => selected.has(part.id)))
    .map((parts) => parts.map((part) => part.id));
}
