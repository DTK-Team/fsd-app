import type { Bounds } from "./frame";

/** Quy đổi toạ độ bản vẽ sang toạ độ bản đồ: `map = world * scale + offset`. */
export interface MapTransform {
  scale: number;
  offsetX: number;
  offsetY: number;
}

export const MINIMAP_WIDTH = 200;
export const MINIMAP_HEIGHT = 140;
const MINIMAP_PADDING = 8;

export function unionOf(boxes: Iterable<Bounds>, seed: Bounds): Bounds {
  const result = { ...seed };
  for (const box of boxes) {
    result.left = Math.min(result.left, box.left);
    result.top = Math.min(result.top, box.top);
    result.right = Math.max(result.right, box.right);
    result.bottom = Math.max(result.bottom, box.bottom);
  }
  return result;
}

/** Đặt `world` vừa khít giữa bản đồ, giữ tỉ lệ. */
export function fitMap(
  world: Bounds,
  width = MINIMAP_WIDTH,
  height = MINIMAP_HEIGHT,
  padding = MINIMAP_PADDING
): MapTransform {
  const worldWidth = Math.max(1, world.right - world.left);
  const worldHeight = Math.max(1, world.bottom - world.top);
  const scale = Math.min((width - padding * 2) / worldWidth, (height - padding * 2) / worldHeight);
  return {
    scale,
    offsetX: width / 2 - ((world.left + world.right) / 2) * scale,
    offsetY: height / 2 - ((world.top + world.bottom) / 2) * scale,
  };
}

export function mapToWorld(point: { x: number; y: number }, map: MapTransform) {
  return { x: (point.x - map.offsetX) / map.scale, y: (point.y - map.offsetY) / map.scale };
}

/** Vị trí tính từ góc dưới-phải của vùng canvas. */
export interface Anchor {
  right: number;
  bottom: number;
}

interface Size {
  width: number;
  height: number;
}

/**
 * Giữ khung nổi nằm trọn trong vùng canvas, nên không đè lên hai thanh bên.
 * `inset` là dải trên và trái đã có thước chiếm.
 */
export function clampAnchor(
  anchor: Anchor,
  element: Size,
  host: Size,
  inset = 0,
  margin = 8
): Anchor {
  const clamp = (value: number, max: number) => Math.min(Math.max(value, margin), max);
  return {
    right: clamp(anchor.right, Math.max(margin, host.width - element.width - inset - margin)),
    bottom: clamp(anchor.bottom, Math.max(margin, host.height - element.height - inset - margin)),
  };
}
