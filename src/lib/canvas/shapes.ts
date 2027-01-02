import type { ShapeKind, ShapeNode } from "@fsd/contract";
import { ELLIPSE_RADIUS } from "./tokens";

export type PolygonKind = "triangle" | "diamond" | "hexagon" | "star" | "note";

const STAR_INNER = 0.4;
/** Góc gấp của giấy ghi chú: 16px trên tờ 180×90. */
const FOLD = { left: 1 - 16 / 180, bottom: 16 / 90 };

/** Đỉnh ngôi sao năm cánh, co giãn cho vừa khít hộp. */
function starOutline(): [number, number][] {
  const points = Array.from({ length: 10 }, (_, i): [number, number] => {
    const angle = (i / 10) * Math.PI * 2 - Math.PI / 2;
    const radius = i % 2 === 0 ? 1 : STAR_INNER;
    return [Math.cos(angle) * radius, Math.sin(angle) * radius];
  });
  const xs = points.map(([x]) => x);
  const ys = points.map(([, y]) => y);
  const [left, top] = [Math.min(...xs), Math.min(...ys)];
  const [width, height] = [Math.max(...xs) - left, Math.max(...ys) - top];
  return points.map(([x, y]) => [(x - left) / width, (y - top) / height]);
}

/** Đỉnh theo tỉ lệ 0..1 của hộp bao. */
const OUTLINES: Record<PolygonKind, [number, number][]> = {
  triangle: [
    [0.5, 0],
    [1, 1],
    [0, 1],
  ],
  diamond: [
    [0.5, 0],
    [1, 0.5],
    [0.5, 1],
    [0, 0.5],
  ],
  hexagon: [
    [0.5, 0],
    [1, 0.25],
    [1, 0.75],
    [0.5, 1],
    [0, 0.75],
    [0, 0.25],
  ],
  star: starOutline(),
  // Đi qua góc gấp rồi vòng lại, để một đường vẽ ra cả viền lẫn nếp gấp.
  note: [
    [0, 0],
    [FOLD.left, 0],
    [FOLD.left, FOLD.bottom],
    [1, FOLD.bottom],
    [FOLD.left, 0],
    [1, FOLD.bottom],
    [1, 1],
    [0, 1],
  ],
};

export const isPolygonKind = (kind: ShapeKind): kind is PolygonKind => kind in OUTLINES;

export function outlinePoints(
  kind: PolygonKind,
  width: number,
  height: number
): [number, number][] {
  return OUTLINES[kind].map(([x, y]) => [x * width, y * height]);
}

/** Elip thật, kể cả khối trong file cũ lưu là ô bo góc ở mức elip. */
export const isEllipseShape = (shape: {
  kind: ShapeKind;
  style: Partial<ShapeNode["style"]>;
}): boolean => shape.kind === "ellipse" || (shape.style.borderRadius ?? 0) >= ELLIPSE_RADIUS;
