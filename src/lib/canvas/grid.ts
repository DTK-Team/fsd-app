export interface GridView {
  x: number;
  y: number;
  scale: number;
}

/**
 * Vị trí lưới (px màn hình) sau khi khung nhìn đổi: dời khung nhìn thì lưới trôi theo,
 * zoom thì lưới đứng yên.
 */
export function nextGridOffset(
  offset: { x: number; y: number },
  before: GridView,
  after: GridView
): { x: number; y: number } {
  if (before.scale !== after.scale) return offset;
  return { x: offset.x + after.x - before.x, y: offset.y + after.y - before.y };
}

/** Toạ độ các chấm dọc theo `length`, làm tròn theo điểm ảnh thật để chấm nào cũng nét như nhau. */
export function gridPositions(
  offset: number,
  length: number,
  spacing: number,
  pixelRatio: number
): number[] {
  const positions: number[] = [];
  if (!(spacing > 0)) return positions;
  const first = ((offset % spacing) + spacing) % spacing;
  for (let at = first; at < length; at += spacing) {
    positions.push(Math.floor(at * pixelRatio));
  }
  return positions;
}
