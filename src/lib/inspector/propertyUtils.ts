import type { BoardCommand, ShapeKind, ShapeNode } from "@fsd/contract";

export const MIN_SHAPE_DIMENSION = 1;
export const MAX_SHAPE_DIMENSION = 10000;
export const MAX_TEXT_LENGTH = 200;
export const MAX_FRAME_NAME_LENGTH = 60;

export const FILL_PRESETS = [
  { label: "Trắng", value: "#FFFFFF" },
  { label: "Xám nhạt", value: "#F4F4F5" },
  { label: "Xanh dương nhạt", value: "#EFF6FF" },
  { label: "Xanh lá nhạt", value: "#ECFDF5" },
  { label: "Vàng nhạt", value: "#FEF8E5" },
  { label: "Hồng nhạt", value: "#FFF1F2" },
] as const;

const TEXT_CAPABLE_KINDS = new Set<ShapeKind>([
  "text",
  "button",
  "input",
  "navbar",
  "ellipse",
  "triangle",
  "diamond",
  "hexagon",
  "star",
  "note",
]);

export type SharedValue<T> = { mixed: false; value: T } | { mixed: true; value: undefined };

export type NumericValidationResult = { ok: true; value: number } | { ok: false; error: string };

export function hasTextSupport(kind: ShapeKind): boolean {
  return TEXT_CAPABLE_KINDS.has(kind);
}

export function readSharedValue<T>(
  nodes: readonly ShapeNode[],
  getter: (node: ShapeNode) => T
): SharedValue<T> {
  if (nodes.length === 0) return { mixed: true, value: undefined };
  const first = getter(nodes[0]);
  for (let i = 1; i < nodes.length; i++) {
    if (getter(nodes[i]) !== first) {
      return { mixed: true, value: undefined };
    }
  }
  return { mixed: false, value: first };
}

export function validateCoordinate(raw: string): NumericValidationResult {
  const num = Number(raw.trim());
  if (!raw.trim() || !Number.isFinite(num)) {
    return { ok: false, error: "Giá trị tọa độ không hợp lệ." };
  }
  return { ok: true, value: Math.round(num * 100) / 100 };
}

export function validateDimension(raw: string): NumericValidationResult {
  const num = Number(raw.trim());
  if (
    !raw.trim() ||
    !Number.isFinite(num) ||
    num < MIN_SHAPE_DIMENSION ||
    num > MAX_SHAPE_DIMENSION
  ) {
    return {
      ok: false,
      error: `Kích thước phải từ ${MIN_SHAPE_DIMENSION} đến ${MAX_SHAPE_DIMENSION} px.`,
    };
  }
  return { ok: true, value: Math.round(num * 100) / 100 };
}

export function validateNonNegative(raw: string, label: string): NumericValidationResult {
  const num = Number(raw.trim());
  if (!raw.trim() || !Number.isFinite(num) || num < 0) {
    return { ok: false, error: `${label} phải lớn hơn hoặc bằng 0.` };
  }
  return { ok: true, value: Math.round(num * 100) / 100 };
}

export function validatePositiveFontSize(raw: string): NumericValidationResult {
  const num = Number(raw.trim());
  if (!raw.trim() || !Number.isFinite(num) || num <= 0) {
    return { ok: false, error: "Cỡ chữ phải lớn hơn 0." };
  }
  return { ok: true, value: Math.round(num) };
}

export function validateOpacityPercent(raw: string): NumericValidationResult {
  const num = Number(raw.trim());
  if (!raw.trim() || !Number.isFinite(num) || num < 0 || num > 100) {
    return { ok: false, error: "Chỉ nhận giá trị 0% – 100%." };
  }
  return { ok: true, value: Math.round(num) / 100 };
}

export function validateTextContent(raw: string): string | null {
  if (raw.length > MAX_TEXT_LENGTH) {
    return "Nội dung không được vượt quá 200 ký tự.";
  }
  return null;
}

export function validateAngle(raw: string): NumericValidationResult {
  const num = Number(raw.trim());
  if (!raw.trim() || !Number.isFinite(num)) {
    return { ok: false, error: "Góc xoay không hợp lệ." };
  }
  return { ok: true, value: Math.round(num * 100) / 100 };
}

export function computeConstrainedSize(
  origWidth: number,
  origHeight: number,
  changed: "width" | "height",
  nextValue: number
): { width: number; height: number } {
  const safeW = Math.max(MIN_SHAPE_DIMENSION, origWidth);
  const safeH = Math.max(MIN_SHAPE_DIMENSION, origHeight);
  const clampedNext = Math.min(MAX_SHAPE_DIMENSION, Math.max(MIN_SHAPE_DIMENSION, nextValue));
  if (changed === "width") {
    const scaledH = Math.round((clampedNext * safeH) / safeW);
    return {
      width: clampedNext,
      height: Math.min(MAX_SHAPE_DIMENSION, Math.max(MIN_SHAPE_DIMENSION, scaledH)),
    };
  }
  const scaledW = Math.round((clampedNext * safeW) / safeH);
  return {
    width: Math.min(MAX_SHAPE_DIMENSION, Math.max(MIN_SHAPE_DIMENSION, scaledW)),
    height: clampedNext,
  };
}

export type TransformField = "x" | "y" | "width" | "height" | "rotation";

export function buildTransformCommand(
  nodes: readonly ShapeNode[],
  field: TransformField,
  value: number,
  constrainProportions = false
): BoardCommand | null {
  const editable = nodes.filter((node) => !node.locked);
  if (editable.length === 0) return null;
  return {
    type: "CommitTransform",
    transforms: editable.map((node) => {
      if (constrainProportions && (field === "width" || field === "height")) {
        const nextSize = computeConstrainedSize(node.width, node.height, field, value);
        return {
          id: node.id,
          x: node.x,
          y: node.y,
          width: nextSize.width,
          height: nextSize.height,
          rotation: node.rotation,
        };
      }
      return {
        id: node.id,
        x: field === "x" ? value : node.x,
        y: field === "y" ? value : node.y,
        width: field === "width" ? value : node.width,
        height: field === "height" ? value : node.height,
        rotation: field === "rotation" ? value : node.rotation,
      };
    }),
  };
}
