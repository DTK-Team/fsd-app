import type { CursorPoint } from "@fsd/contract";

/** Khung nhìn của canvas: mức zoom và độ dời của bản vẽ so với góc vùng canvas. */
export interface CanvasView {
  scale: number;
  x: number;
  y: number;
}

/** Điểm trong vùng canvas → điểm trên bản vẽ (dùng để gửi cho người khác). */
export const screenToWorld = ({ x, y }: CursorPoint, view: CanvasView): CursorPoint => ({
  x: (x - view.x) / view.scale,
  y: (y - view.y) / view.scale,
});

/** Điểm trên bản vẽ → điểm trong vùng canvas, theo khung nhìn của máy đang xem. */
export const worldToScreen = ({ x, y }: CursorPoint, view: CanvasView): CursorPoint => ({
  x: x * view.scale + view.x,
  y: y * view.scale + view.y,
});
