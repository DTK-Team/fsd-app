import type { Bounds } from "./frame";

export interface Size {
  width: number;
  height: number;
}

const GAP = 12;
/** Chừa chỗ cho chốt xoay phía trên khối đang chọn. */
const ROTATE_ROOM = 48;

/**
 * Góc trên trái của bảng nổi đặt cạnh khối (toạ độ màn hình) mà không đè lên khối: lần lượt thử
 * bên phải, bên trái, phía dưới, phía trên; không chỗ nào đủ thì chọn phía còn rộng nhất.
 */
export function placePanel(target: Bounds, panel: Size, view: Size) {
  const clampX = (x: number) => Math.max(GAP, Math.min(x, view.width - panel.width - GAP));
  const clampY = (y: number) => Math.max(GAP, Math.min(y, view.height - panel.height - GAP));
  const sides = [
    {
      space: view.width - target.right - panel.width,
      left: target.right + GAP,
      top: clampY(target.top),
    },
    {
      space: target.left - panel.width,
      left: target.left - GAP - panel.width,
      top: clampY(target.top),
    },
    {
      space: view.height - target.bottom - panel.height,
      left: clampX(target.left),
      top: target.bottom + GAP,
    },
    {
      space: target.top - ROTATE_ROOM - panel.height,
      left: clampX(target.left),
      top: target.top - ROTATE_ROOM - panel.height,
    },
  ];
  const fit = sides.find((side) => side.space >= GAP * 2);
  const { left, top } = fit ?? [...sides].sort((a, b) => b.space - a.space)[0];
  return fit ? { left, top } : { left: clampX(left), top: clampY(top) };
}
