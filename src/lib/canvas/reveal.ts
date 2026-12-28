export const REVEAL_FADE_MS = 350;
/** Khối xa tâm nhất bắt đầu hiện sau khối ở tâm chừng này. */
export const REVEAL_SPREAD_MS = 500;

/** Độ trễ hiện của từng điểm, tăng dần theo khoảng cách tới `center`: lan từ trong ra ngoài. */
export function revealDelays(
  points: readonly { x: number; y: number }[],
  center: { x: number; y: number }
): number[] {
  const distances = points.map((point) => Math.hypot(point.x - center.x, point.y - center.y));
  let nearest = Infinity;
  let farthest = 0;
  for (const distance of distances) {
    nearest = Math.min(nearest, distance);
    farthest = Math.max(farthest, distance);
  }
  // Tính từ khối gần tâm nhất, để cụm nằm lệch một góc vẫn hiện lần lượt.
  const range = farthest - nearest;
  return distances.map((distance) =>
    range > 0 ? ((distance - nearest) / range) * REVEAL_SPREAD_MS : 0
  );
}
