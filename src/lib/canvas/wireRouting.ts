import type { Bounds } from "./frame";

/** Tìm đường ngang dọc cho dây nối sao cho không đi xuyên qua khối. */
export interface WirePoint {
  x: number;
  y: number;
}

export interface WireEnd {
  point: WirePoint;
  /** Khối đầu dây đang bám; null là đầu tự do. */
  box: Bounds | null;
  ellipse?: boolean;
}

/** Hướng đơn vị theo trục: 0 phải, 1 xuống, 2 trái, 3 lên. */
type Direction = 0 | 1 | 2 | 3;
const STEPS: readonly WirePoint[] = [
  { x: 1, y: 0 },
  { x: 0, y: 1 },
  { x: -1, y: 0 },
  { x: 0, y: -1 },
];

/** Khoảng hở giữa dây và khối. */
const GAP = 20;
/** Đoạn dây chạy sát mép khối hơn mức này cũng coi như đè lên khối. */
const HUG = 3;
/** Phạt mỗi lần bẻ góc, để đường ít khúc nhất. */
const TURN_COST = 60;
/** Đi trong khoảng hở quanh khối đắt hơn đi chỗ trống. */
const CROWD_COST = 3;
const CORNER_SLACK = 0.5;

const inflate = (box: Bounds, by: number): Bounds => ({
  left: box.left - by,
  top: box.top - by,
  right: box.right + by,
  bottom: box.bottom + by,
});

/** Đoạn a-b có đi vào phần ruột của hộp không (chạm viền thì không tính). */
export function segmentCrosses(a: WirePoint, b: WirePoint, box: Bounds): boolean {
  // Liang–Barsky: thu dần khoảng tham số nằm trong hộp.
  let enter = 0;
  let leave = 1;
  const dx = b.x - a.x;
  const dy = b.y - a.y;
  const edges: [number, number][] = [
    [-dx, a.x - box.left],
    [dx, box.right - a.x],
    [-dy, a.y - box.top],
    [dy, box.bottom - a.y],
  ];
  for (const [p, q] of edges) {
    if (p === 0) {
      if (q <= 0) return false;
    } else if (p < 0) enter = Math.max(enter, q / p);
    else leave = Math.min(leave, q / p);
  }
  return leave - enter > 1e-6;
}

/** Các hướng được phép rời đầu dây: ra khỏi khối. Đầu tự do thì hướng nào cũng được. */
function exits({ point, box, ellipse }: WireEnd, toward: WirePoint): Direction[] {
  if (!box) return [0, 1, 2, 3];
  const distances = [
    box.right - point.x,
    box.bottom - point.y,
    point.x - box.left,
    point.y - box.top,
  ];
  if (ellipse) {
    const x = (point.x - (box.left + box.right) / 2) / (box.right - box.left);
    const y = (point.y - (box.top + box.bottom) / 2) / (box.bottom - box.top);
    if (Math.abs(x) >= Math.abs(y)) return [x >= 0 ? 0 : 2];
    return [y >= 0 ? 1 : 3];
  }
  const nearest = Math.min(...distances);
  const sides = ([0, 1, 2, 3] as const).filter((d) => distances[d] - nearest < CORNER_SLACK);
  // Ở góc có hai hướng: ưu tiên hướng nhìn về phía đầu kia.
  const facing = (d: Direction) =>
    STEPS[d].x * (toward.x - point.x) + STEPS[d].y * (toward.y - point.y);
  return sides.sort((a, b) => facing(b) - facing(a));
}

/** Điểm ngay ngoài khối theo hướng `direction`, để dây rời khối vuông góc. */
function stub({ point, box }: WireEnd, direction: Direction, others: readonly Bounds[]): WirePoint {
  if (!box) return point;
  const edge = [box.right, box.bottom, box.left, box.top][direction];
  const sign = direction < 2 ? 1 : -1;
  const horizontal = direction % 2 === 0;
  let gap = GAP;
  // Khối khác nằm sát phía trước thì chỉ đi tới giữa khe.
  for (const other of others) {
    const facing = horizontal
      ? point.y > other.top && point.y < other.bottom
      : point.x > other.left && point.x < other.right;
    if (!facing) continue;
    const near = horizontal
      ? direction === 0
        ? other.left
        : other.right
      : direction === 1
        ? other.top
        : other.bottom;
    const room = (near - edge) * sign;
    if (room >= 0) gap = Math.min(gap, room / 2);
  }
  return horizontal ? { x: edge + sign * gap, y: point.y } : { x: point.x, y: edge + sign * gap };
}

const directionOf = (a: WirePoint, b: WirePoint): Direction | null => {
  const dx = b.x - a.x;
  const dy = b.y - a.y;
  if (Math.abs(dx) > 0.01 && Math.abs(dy) > 0.01) return null;
  if (Math.abs(dx) > 0.01) return dx > 0 ? 0 : 2;
  if (Math.abs(dy) > 0.01) return dy > 0 ? 1 : 3;
  return null;
};

/** Bỏ điểm trùng và điểm nằm giữa hai đoạn cùng phương. */
function simplify(points: WirePoint[]): WirePoint[] {
  const distinct = points.filter(
    (p, i) => i === 0 || Math.hypot(p.x - points[i - 1].x, p.y - points[i - 1].y) > 0.01
  );
  return distinct.filter((p, i) => {
    if (i === 0 || i === distinct.length - 1) return true;
    const into = directionOf(distinct[i - 1], p);
    return into === null || into !== directionOf(p, distinct[i + 1]);
  });
}

/**
 * Đường gấp khúc ngang dọc có sẵn có dùng được không: rời và vào khối từ phía ngoài, và các
 * đoạn không đè lên khối nào.
 */
export function isClear(
  points: WirePoint[],
  from: WireEnd,
  to: WireEnd,
  obstacles: readonly Bounds[]
): boolean {
  const path = simplify(points);
  if (path.length < 2) return true;
  const last = path.length - 1;
  const outward = (end: WireEnd, next: WirePoint, other: WirePoint) => {
    if (!end.box) return true;
    const direction = directionOf(end.point, next);
    return direction !== null && exits(end, other).includes(direction);
  };
  if (!outward(from, path[1], to.point) || !outward(to, path[last - 1], from.point)) return false;
  return path.slice(1).every((point, i) => {
    const a = path[i];
    const own = [
      { box: from.box, skip: i === 0 },
      { box: to.box, skip: i === last - 1 },
    ];
    return (
      own.every(({ box, skip }) => !box || skip || !segmentCrosses(a, point, inflate(box, HUG))) &&
      obstacles.every((box) => !segmentCrosses(a, point, inflate(box, HUG)))
    );
  });
}

const uniqueSorted = (values: number[]) =>
  [...new Set(values.map((v) => Math.round(v * 100) / 100))].sort((a, b) => a - b);

/** Đường ngang dọc ngắn và ít khúc nhất giữa hai đầu mà không đi xuyên khối; gồm cả hai đầu. */
export function routeAround(from: WireEnd, to: WireEnd, obstacles: readonly Bounds[]): WirePoint[] {
  const boxes = [from.box, to.box, ...obstacles].filter((box): box is Bounds => box !== null);
  const startDirections = exits(from, to.point);
  const endDirections = exits(to, from.point);
  const startDirection = startDirections[0];
  const endDirection = endDirections[0];
  const s = stub(
    from,
    startDirection,
    boxes.filter((box) => box !== from.box)
  );
  const t = stub(
    to,
    endDirection,
    boxes.filter((box) => box !== to.box)
  );

  // Lưới chỉ gồm các đường đáng đi: qua hai đầu, quanh mỗi khối, và giữa các khe.
  const lines = (low: "left" | "top", high: "right" | "bottom", a: number, b: number) => {
    const values = [a, b, (a + b) / 2];
    for (const box of boxes) values.push(box[low] - GAP, box[high] + GAP);
    const edges = uniqueSorted(boxes.flatMap((box) => [box[low], box[high]]));
    edges.slice(1).forEach((edge, i) => values.push((edge + edges[i]) / 2));
    return uniqueSorted(values);
  };
  const xs = lines("left", "right", s.x, t.x);
  const ys = lines("top", "bottom", s.y, t.y);
  const width = xs.length;
  const indexOf = (p: WirePoint) =>
    ys.indexOf(Math.round(p.y * 100) / 100) * width + xs.indexOf(Math.round(p.x * 100) / 100);
  const pointOf = (cell: number) => ({ x: xs[cell % width], y: ys[Math.floor(cell / width)] });
  const solid = boxes.map((box) => inflate(box, -0.5));
  const crowded = boxes.map((box) => inflate(box, GAP - 1));

  // Dijkstra trên (ô, hướng đang đi).
  const start = indexOf(s) * 4 + startDirection;
  const goal = indexOf(t);
  const cost = new Map<number, number>([[start, 0]]);
  const back = new Map<number, number>();
  const queue: [number, number][] = [[0, start]];
  const push = (item: [number, number]) => {
    let i = queue.push(item) - 1;
    while (i > 0) {
      const parent = (i - 1) >> 1;
      if (queue[parent][0] <= item[0]) break;
      queue[i] = queue[parent];
      i = parent;
    }
    queue[i] = item;
  };
  const pop = (): [number, number] => {
    const top = queue[0];
    const item = queue.pop()!;
    if (queue.length > 0) {
      let i = 0;
      for (;;) {
        let child = i * 2 + 1;
        if (child >= queue.length) break;
        if (child + 1 < queue.length && queue[child + 1][0] < queue[child][0]) child += 1;
        if (queue[child][0] >= item[0]) break;
        queue[i] = queue[child];
        i = child;
      }
      queue[i] = item;
    }
    return top;
  };

  let best: { state: number; total: number } | null = null;
  while (queue.length > 0) {
    const [spent, state] = pop();
    if (best && spent >= best.total) break;
    if (spent > (cost.get(state) ?? Infinity)) continue;
    const cell = state >> 2;
    const heading = (state & 3) as Direction;
    if (cell === goal) {
      // Đoạn cuối đi ngược lại hướng rời khối đích; đang đi ra xa thì không vào được.
      const arrive = ((endDirection + 2) % 4) as Direction;
      if (to.box && heading === endDirection) continue;
      const total = spent + (to.box && heading !== arrive ? TURN_COST : 0);
      if (!best || total < best.total) best = { state, total };
      continue;
    }
    const here = pointOf(cell);
    const column = cell % width;
    const row = Math.floor(cell / width);
    for (const direction of [0, 1, 2, 3] as const) {
      if (direction === (heading + 2) % 4) continue;
      const x = column + STEPS[direction].x;
      const y = row + STEPS[direction].y;
      if (x < 0 || y < 0 || x >= width || y >= ys.length) continue;
      const next = y * width + x;
      const there = pointOf(next);
      if (solid.some((box) => segmentCrosses(here, there, box))) continue;
      const length = Math.abs(there.x - here.x) + Math.abs(there.y - here.y);
      const factor = crowded.some((box) => segmentCrosses(here, there, box)) ? CROWD_COST : 1;
      const total = spent + length * factor + (direction === heading ? 0 : TURN_COST);
      const key = next * 4 + direction;
      if (total < (cost.get(key) ?? Infinity)) {
        cost.set(key, total);
        back.set(key, state);
        push([total, key]);
      }
    }
  }
  // Hai khối chồng lên nhau thì không có đường sạch: nối thẳng theo chữ L.
  if (!best) return simplify([from.point, s, { x: t.x, y: s.y }, t, to.point]);
  const cells: WirePoint[] = [];
  for (let state: number | undefined = best.state; state !== undefined; state = back.get(state)) {
    cells.unshift(pointOf(state >> 2));
  }
  return simplify([from.point, s, ...cells.slice(1, -1), t, to.point]);
}
