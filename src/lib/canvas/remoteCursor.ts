export interface ViewportTransform {
  x: number;
  y: number;
  scale: number;
}

export interface ViewportSize {
  width: number;
  height: number;
}

export interface Point2D {
  x: number;
  y: number;
}

export type CursorEdge = "left" | "right" | "top" | "bottom";

export interface ProjectedRemoteCursor {
  offscreen: boolean;
  /** Tọa độ màn hình (px) tính từ góc trên-trái của viewport canvas. */
  x: number;
  y: number;
  /** Mép màn hình nơi ghim chỉ báo khi offscreen; null nếu đang trong vùng nhìn. */
  edge: CursorEdge | null;
  /** Góc mũi tên (độ, 0° = chỉ sang phải, 90° = xuống dưới) hướng về phía peer. */
  angleDeg: number;
}

export const OFFSCREEN_EDGE_MARGIN = 16;

export function screenToWorld(point: Point2D, viewport: ViewportTransform): Point2D {
  const safeScale = viewport.scale > 0 ? viewport.scale : 1;
  return {
    x: (point.x - viewport.x) / safeScale,
    y: (point.y - viewport.y) / safeScale,
  };
}

export function worldToScreen(point: Point2D, viewport: ViewportTransform): Point2D {
  const safeScale = viewport.scale > 0 ? viewport.scale : 1;
  return {
    x: point.x * safeScale + viewport.x,
    y: point.y * safeScale + viewport.y,
  };
}

/**
 * Chiếu tọa độ con trỏ world-space của peer lên viewport hiện tại.
 * Nếu peer nằm ngoài khung nhìn, kẹp điểm lên đúng mép màn hình theo hướng từ tâm viewport tới peer.
 */
export function projectRemoteCursor(
  worldPoint: Point2D,
  viewport: ViewportTransform,
  viewSize: ViewportSize,
  margin = OFFSCREEN_EDGE_MARGIN
): ProjectedRemoteCursor {
  const screen = worldToScreen(worldPoint, viewport);
  const w = Math.max(1, viewSize.width);
  const h = Math.max(1, viewSize.height);

  if (screen.x >= 0 && screen.x <= w && screen.y >= 0 && screen.y <= h) {
    return {
      offscreen: false,
      x: screen.x,
      y: screen.y,
      edge: null,
      angleDeg: 0,
    };
  }

  const cx = w / 2;
  const cy = h / 2;
  const dx = screen.x - cx;
  const dy = screen.y - cy;
  const padX = Math.min(margin, w / 2 - 1);
  const padY = Math.min(margin, h / 2 - 1);
  const halfW = Math.max(1, cx - padX);
  const halfH = Math.max(1, cy - padY);

  const tx = dx !== 0 ? halfW / Math.abs(dx) : Infinity;
  const ty = dy !== 0 ? halfH / Math.abs(dy) : Infinity;
  const t = Math.min(tx, ty);

  const clampedX = Math.min(w - padX, Math.max(padX, cx + dx * t));
  const clampedY = Math.min(h - padY, Math.max(padY, cy + dy * t));

  let edge: CursorEdge;
  if (tx <= ty) {
    edge = dx >= 0 ? "right" : "left";
  } else {
    edge = dy >= 0 ? "bottom" : "top";
  }

  const angleDeg = (Math.atan2(dy, dx) * 180) / Math.PI;
  return {
    offscreen: true,
    x: clampedX,
    y: clampedY,
    edge,
    angleDeg,
  };
}
