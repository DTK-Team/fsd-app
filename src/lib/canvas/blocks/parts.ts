import type { ShapeKind, ShapeStyle } from "@fsd/contract";
import type { ConnectorCap, ConnectorRoute, Via } from "../connector";
import type { PolygonKind } from "../shapes";
import { NODE_COLORS } from "../tokens";
import { ICON_FONT_FAMILY, ICONS, type IconName } from "./icons";

/** Một khối v1 trong element ghép; toạ độ tính từ góc trên-trái của element. */
export interface BlockPart {
  kind: ShapeKind;
  x: number;
  y: number;
  width: number;
  height: number;
  rotation?: number;
  text?: string;
  style?: Partial<ShapeStyle>;
  /** Mẫu gồm nhiều component: các phần cùng `unit` dính liền, khác `unit` kéo riêng được. */
  unit?: string;
  /** Phần của một tác nhân (actor). */
  actor?: boolean;
  connector?: ConnectorPart;
}

/** Dây nối trong thư viện; `unit` là component cùng mẫu mà đầu dây nối vào. */
interface ConnectorPartEnd {
  unit?: string;
  cap?: ConnectorCap;
  label?: string;
}

export interface ConnectorPart {
  from: ConnectorPartEnd;
  to: ConnectorPartEnd;
  label: string;
  route?: ConnectorRoute;
  via?: Via[];
}

export interface BlockPreset {
  id: string;
  label: string;
  /** Tên tiếng Anh và từ khóa phụ để tìm kiếm. */
  keywords: string;
  parts: readonly BlockPart[];
}

interface TextOptions extends Partial<ShapeStyle> {
  height?: number;
}

const C = NODE_COLORS;
export const PILL_RADIUS = 999;
const LINE_HEIGHT = 1.25;
const ICON_PADDING = 2; // Konva cắt mất ký tự khi khung chữ vừa khít

export const preset = (
  id: string,
  label: string,
  keywords: string,
  parts: BlockPart[]
): BlockPreset => ({ id, label, keywords, parts });

export const box = (
  x: number,
  y: number,
  width: number,
  height: number,
  style: Partial<ShapeStyle> = {}
): BlockPart => {
  // Ô vuông bo tới nửa cạnh là hình tròn: dùng elip thật, kéo to vẫn tròn.
  const isRound = width === height && (style.borderRadius ?? 0) * 2 >= width;
  return { kind: isRound ? "ellipse" : "rect", x, y, width, height, style };
};

export const fill = (
  x: number,
  y: number,
  width: number,
  height: number,
  color: string,
  borderRadius = 0
) => box(x, y, width, height, { fill: color, stroke: null, strokeWidth: 0, borderRadius });

export const hline = (x: number, y: number, width: number, color: string = C.divider) =>
  fill(x, y, width, 1, color);

export const circle = (x: number, y: number, size: number, style: Partial<ShapeStyle> = {}) =>
  shape("ellipse", x, y, size, size, style);

/** Một hình cơ bản thật (elip, tam giác, thoi, lục giác, sao). */
export function shape(
  kind: "ellipse" | PolygonKind,
  x: number,
  y: number,
  width: number,
  height: number,
  style: Partial<ShapeStyle> = {}
): BlockPart {
  return { kind, x, y, width, height, style };
}

/** Đoạn thẳng nối hai điểm, dựng bằng một khối mảnh xoay quanh góc trên-trái. */
export function segment(
  x1: number,
  y1: number,
  x2: number,
  y2: number,
  color: string = C.text,
  thickness = 2
): BlockPart {
  const angle = Math.atan2(y2 - y1, x2 - x1);
  const half = thickness / 2;
  return {
    ...fill(
      x1 + Math.sin(angle) * half,
      y1 - Math.cos(angle) * half,
      Math.hypot(x2 - x1, y2 - y1),
      thickness,
      color
    ),
    rotation: (angle * 180) / Math.PI,
  };
}

interface LinkOptions {
  from?: ConnectorPartEnd;
  to?: ConnectorPartEnd;
  label?: string;
  dashed?: boolean;
  route?: ConnectorRoute;
  via?: Via[];
}

const LINK_LENGTH = 180;
/** Dây không thẳng đặt chéo, kẻo hai đầu ngang hàng thì trông như đường thẳng. */
const ROUTED_END = { x: 160, y: 80 };
/** Vòng tự nối: đầu "from" và độ dời tới đầu "to" (lên trên, sang trái). */
const LOOP_FROM = { x: 24, y: 48 };
const LOOP_END = { x: -24, y: -24 };

/** Dây nối: kéo hai đầu vào component để nối, dây tự chạy theo khi component di chuyển. */
export const link = ({
  from = {},
  to = {},
  label = "",
  dashed,
  route,
  via,
}: LinkOptions = {}): BlockPart => {
  const origin = route === "loop" ? LOOP_FROM : { x: 0, y: 0 };
  const end = route === "loop" ? LOOP_END : route ? ROUTED_END : { x: LINK_LENGTH, y: 0 };
  return {
    ...box(origin.x, origin.y, Math.hypot(end.x, end.y), 1, {
      fill: null,
      ...(dashed && { strokeStyle: "dashed" }),
    }),
    ...(route && { rotation: (Math.atan2(end.y, end.x) * 180) / Math.PI }),
    connector: { from, to, label, ...(route && { route }), ...(via && { via }) },
  };
};

/** Dời một cụm phần tử đến vị trí mới. */
export const place = (parts: readonly BlockPart[], x: number, y: number): BlockPart[] =>
  parts.map((part) => ({ ...part, x: part.x + x, y: part.y + y }));

export const unit = (name: string, parts: readonly BlockPart[]): BlockPart[] =>
  parts.map((part) => ({ ...part, unit: name }));

export const polyline = (points: [number, number][], thickness = 2) =>
  points.slice(1).map(([x, y], i) => segment(points[i][0], points[i][1], x, y, C.text, thickness));

export const outline = (points: [number, number][]) => polyline([...points, points[0]]);

export function label(
  x: number,
  y: number,
  width: number,
  text: string,
  options: TextOptions = {}
) {
  const { height, ...style } = options;
  const fontSize = style.fontSize ?? 14;
  const lines = text.split("\n").length;
  return {
    kind: "text",
    x,
    y,
    width,
    height: height ?? Math.ceil(lines * fontSize * LINE_HEIGHT),
    text,
    style: { fontSize, wordWrap: lines > 1, ...style },
  } satisfies BlockPart;
}

export const muted = (
  x: number,
  y: number,
  width: number,
  text: string,
  options: TextOptions = {}
) => label(x, y, width, text, { fontSize: 12, color: C.textMuted, ...options });

export const icon = (
  x: number,
  y: number,
  name: IconName,
  size = 20,
  color: string = C.text
): BlockPart => ({
  kind: "text",
  x: x - ICON_PADDING,
  y: y - ICON_PADDING,
  width: size + ICON_PADDING * 2,
  height: size + ICON_PADDING * 2,
  text: ICONS[name].glyph,
  style: {
    fontFamily: ICON_FONT_FAMILY,
    fontSize: size,
    color,
    textAlign: "center",
    verticalAlign: "middle",
    wordWrap: false,
  },
});

export const button = (
  x: number,
  y: number,
  width: number,
  height: number,
  text: string,
  style: Partial<ShapeStyle> = {}
): BlockPart => ({ kind: "button", x, y, width, height, text, style });

export const outlineButton = (
  x: number,
  y: number,
  width: number,
  height: number,
  text: string,
  style: Partial<ShapeStyle> = {}
) =>
  button(x, y, width, height, text, {
    fill: C.background,
    stroke: C.text,
    strokeWidth: 1,
    color: C.text,
    ...style,
  });

export const field = (
  x: number,
  y: number,
  width: number,
  height: number,
  text: string,
  style: Partial<ShapeStyle> = {}
): BlockPart => ({ kind: "input", x, y, width, height, text, style });

export const ellipse = (
  x: number,
  y: number,
  width: number,
  height: number,
  text: string,
  style: Partial<ShapeStyle> = {}
): BlockPart => ({ ...shape("ellipse", x, y, width, height, style), text });

export const picture = (x: number, y: number, width: number, height: number): BlockPart => ({
  kind: "image",
  x,
  y,
  width,
  height,
});

/** Lặp phần tử theo hàng/cột. */
export const repeat = <T>(items: readonly T[], build: (item: T, index: number) => BlockPart[]) =>
  items.flatMap(build);
