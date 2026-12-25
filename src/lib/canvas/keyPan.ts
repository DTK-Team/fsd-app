const DIRECTIONS: Record<string, { x: number; y: number }> = {
  KeyW: { x: 0, y: -1 },
  KeyA: { x: -1, y: 0 },
  KeyS: { x: 0, y: 1 },
  KeyD: { x: 1, y: 0 },
};
const SPEED = 900; // px màn hình mỗi giây
const MAX_FRAME = 50; // ms; tab bị khựng thì không nhảy một quãng xa

/** Theo vị trí phím, không phụ thuộc chữ hoa/thường. */
export const isPanKey = (code: string) => Object.hasOwn(DIRECTIONS, code);

/** Quãng dời khung nhìn trong `elapsed` ms khi đang giữ các phím `held`; đi chéo không nhanh hơn. */
export function panStep(held: Iterable<string>, elapsed: number): { x: number; y: number } {
  let x = 0;
  let y = 0;
  for (const code of held) {
    if (!isPanKey(code)) continue;
    x += DIRECTIONS[code].x;
    y += DIRECTIONS[code].y;
  }
  const length = Math.hypot(x, y);
  if (length === 0) return { x: 0, y: 0 };
  const distance = (SPEED * Math.min(Math.max(elapsed, 0), MAX_FRAME)) / 1000 / length;
  return { x: x * distance, y: y * distance };
}
