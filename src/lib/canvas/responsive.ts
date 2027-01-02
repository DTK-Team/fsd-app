import type { ShapeNode, ShapeTransform } from "@fsd/contract";
import { ICON_FONT_FAMILY } from "./blocks/icons";
import { isConnector } from "./connector";
import type { BoxBounds } from "./frame";
import { MAX_LINE_THICKNESS } from "./tokens";

/** Khối vuông nhỏ (icon, ảnh đại diện, ô chọn) giữ nguyên bề ngang. */
const SMALL_SQUARE = 64;
/** Khối thấp hơn mức này (chữ, đường kẻ, thanh nhỏ) giữ nguyên bề cao. */
const SMALL_HEIGHT = 48;
const SMALL_IMAGE = 80;
/** Khe hở tới mức này là lề: giữ nguyên, phần dư dồn vào chỗ rộng hơn. */
const PADDING_LIMIT = 24;
/** Ảnh phủ từ tỉ lệ này của một chiều thì nhận hết phần dư của chiều đó. */
const HERO_RATIO = 0.6;

type Axis = "x" | "y";

/** Component chỉ gồm khối thẳng thì dàn lại được; hình vẽ bằng nét xiên hay dây nối thì co giãn đều. */
export const isFluid = (parts: readonly ShapeNode[]) =>
  parts.every((part) => part.rotation === 0 && !isConnector(part));

function keepsWidth(part: ShapeNode, total: number): boolean {
  if (part.style.fontFamily === ICON_FONT_FAMILY) return true;
  if (part.width <= MAX_LINE_THICKNESS) return true;
  if (part.kind === "button") return part.width < total / 2;
  if (part.kind === "image") return part.width <= SMALL_IMAGE;
  if (part.kind === "text" || part.kind === "input") return false;
  return Math.max(part.width, part.height) <= SMALL_SQUARE;
}

function keepsHeight(part: ShapeNode): boolean {
  if (part.kind === "text" || part.kind === "button" || part.kind === "input") return true;
  if (part.kind === "image") return part.height <= SMALL_IMAGE;
  return part.height <= SMALL_HEIGHT;
}

/** Hàm quy đổi toạ độ trên một chiều: đoạn có phần cứng giữ nguyên, đoạn co giãn nhận phần chênh. */
function axisMap(parts: readonly ShapeNode[], axis: Axis, from: BoxBounds, to: BoxBounds) {
  const isX = axis === "x";
  const origin = isX ? from.left : from.top;
  const target = isX ? to.left : to.top;
  const size = isX ? from.width : from.height;
  const nextSize = isX ? to.width : to.height;
  const spans = parts.map((part) => {
    const start = (isX ? part.x : part.y) - origin;
    const length = isX ? part.width : part.height;
    return {
      part,
      start,
      end: start + length,
      isRigid: isX ? keepsWidth(part, size) : keepsHeight(part),
      isHero: part.kind === "image" && length >= size * HERO_RATIO,
    };
  });
  const cuts = [...new Set([0, size, ...spans.flatMap((s) => [s.start, s.end])])].sort(
    (a, b) => a - b
  );
  const segments = cuts.slice(1).map((end, i) => {
    const start = cuts[i];
    const covering = spans.filter((s) => s.start <= start && s.end >= end);
    return {
      start,
      length: end - start,
      isRigid: covering.some((s) => s.isRigid),
      isHero: covering.some((s) => s.isHero),
    };
  });
  const delta = nextSize - size;
  // Ưu tiên: ảnh lớn, rồi các khoảng rộng, cuối cùng mọi đoạn không cứng.
  const tiers = [
    segments.map((s) => (s.isHero && !s.isRigid ? s.length : 0)),
    segments.map((s) => (!s.isRigid && s.length > PADDING_LIMIT ? s.length : 0)),
    segments.map((s) => (s.isRigid ? 0 : s.length)),
  ];
  const sum = (values: number[]) => values.reduce((total, value) => total + value, 0);
  const weights = tiers.find((tier) => sum(tier) > 0 && sum(tier) + delta >= 0);
  // Thu nhỏ quá phần co được thì đành co đều cả phần cứng.
  if (!weights) return (value: number) => target + (value - origin) * (nextSize / size);
  const total = sum(weights);
  const lengths = segments.map((s, i) => s.length + (delta * weights[i]) / total);
  return (value: number) => {
    const local = value - origin;
    let result = target;
    for (const [i, segment] of segments.entries()) {
      if (local <= segment.start) break;
      const part = Math.min(1, (local - segment.start) / segment.length);
      result += lengths[i] * part;
    }
    return result;
  };
}

/** Dàn lại component theo khung mới: chữ và nút giữ cỡ, ảnh và khoảng trống co giãn. */
export function layoutParts(
  parts: readonly ShapeNode[],
  from: BoxBounds,
  to: BoxBounds
): ShapeTransform[] {
  const mapX = axisMap(parts, "x", from, to);
  const mapY = axisMap(parts, "y", from, to);
  return parts.map(({ id, x, y, width, height, rotation }) => ({
    id,
    x: mapX(x),
    y: mapY(y),
    width: Math.max(1, mapX(x + width) - mapX(x)),
    height: Math.max(1, mapY(y + height) - mapY(y)),
    rotation,
  }));
}
