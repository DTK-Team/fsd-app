import type { Bounds } from "./frame";

/** Ngưỡng theo pixel màn hình: vào trong `SNAP_PX` thì hít, ra quá `RELEASE_PX` mới nhả. */
export const SNAP_PX = 6;
export const RELEASE_PX = 8;

const EPSILON = 0.001;

type Axis = "x" | "y";
/** Số nhỏ hơn được ưu tiên khi hai điểm hít cách đều nhau. */
const PRIORITY = { center: 0, edge: 1, spacing: 2 } as const;

interface Line {
  pos: number;
  kind: "center" | "edge";
  box: Bounds;
}

export interface SnapIndex {
  /** Cạnh và tâm của mọi đích (kể cả frame cha), sắp theo vị trí để tìm nhị phân. */
  lines: Record<Axis, Line[]>;
  /** Các khối cùng cấp (không gồm frame cha), sắp theo cạnh đầu: dùng cho cách đều và cùng cỡ. */
  boxes: Record<Axis, Bounds[]>;
}

/** Đường hoặc đoạn hiển thị khi đang hít. `at` là toạ độ trên trục còn lại. */
export type Guide =
  | { type: "line"; axis: Axis; pos: number; from: number; to: number }
  | { type: "gap"; axis: Axis; from: number; to: number; at: number; size: number };

/** Vị trí đang giữ trên từng trục, để chưa ra quá `release` thì chưa nhả. */
export interface SnapHold {
  x: number | null;
  y: number | null;
}

export const NO_HOLD: SnapHold = { x: null, y: null };

interface Thresholds {
  snap: number;
  release: number;
}

export const thresholdsAt = (scale: number): Thresholds => ({
  snap: SNAP_PX / scale,
  release: RELEASE_PX / scale,
});

interface Candidate {
  /** Giá trị sau khi hít của đại lượng đang chỉnh (cạnh đầu khi kéo, cạnh đang resize). */
  value: number;
  priority: number;
  /** Khoảng cách tới khối đích trên trục còn lại. */
  away: number;
}

const START = { x: "left", y: "top" } as const;
const END = { x: "right", y: "bottom" } as const;
const OTHER = { x: "y", y: "x" } as const;

const sizeOf = (box: Bounds, axis: Axis) => box[END[axis]] - box[START[axis]];
const centerOf = (box: Bounds, axis: Axis) => (box[START[axis]] + box[END[axis]]) / 2;
const same = (a: number, b: number) => Math.abs(a - b) < EPSILON;

/** Khoảng hở giữa hai hộp trên một trục; 0 nếu chồng nhau. */
const apart = (a: Bounds, b: Bounds, axis: Axis) =>
  Math.max(0, a[START[axis]] - b[END[axis]], b[START[axis]] - a[END[axis]]);

export function buildSnapIndex(
  targets: readonly Bounds[],
  parent: Bounds | null = null,
  /** Vùng chỉ để căn hàng (thanh đầu trang, màn hình của frame thiết bị). */
  areas: readonly Bounds[] = []
): SnapIndex {
  const all = [...targets, ...(parent ? [parent] : []), ...areas];
  const lines = (axis: Axis): Line[] =>
    all
      .flatMap((box): Line[] => [
        { pos: box[START[axis]], kind: "edge", box },
        { pos: centerOf(box, axis), kind: "center", box },
        { pos: box[END[axis]], kind: "edge", box },
      ])
      .sort((a, b) => a.pos - b.pos);
  const boxes = (axis: Axis) => [...targets].sort((a, b) => a[START[axis]] - b[START[axis]]);
  return {
    lines: { x: lines("x"), y: lines("y") },
    boxes: { x: boxes("x"), y: boxes("y") },
  };
}

/** Các đường nằm trong `pos ± range`. */
function near(lines: readonly Line[], pos: number, range: number): Line[] {
  let low = 0;
  let high = lines.length;
  while (low < high) {
    const middle = (low + high) >> 1;
    if (lines[middle].pos < pos - range) low = middle + 1;
    else high = middle;
  }
  let end = low;
  while (end < lines.length && lines[end].pos <= pos + range) end++;
  return lines.slice(low, end);
}

/** Khối thẳng hàng với `box` theo trục (chồng nhau ở trục còn lại), theo thứ tự dọc trục. */
const rowOf = (index: SnapIndex, box: Bounds, axis: Axis) =>
  index.boxes[axis].filter((other) => apart(box, other, OTHER[axis]) === 0);

/** Các khoảng trống dương giữa những khối liền nhau trong hàng. */
function gapsOf(row: readonly Bounds[], axis: Axis) {
  return row.slice(1).flatMap((next, i) => {
    const previous = row[i];
    const size = next[START[axis]] - previous[END[axis]];
    return size > 0 ? [{ previous, next, size }] : [];
  });
}

/** Vị trí cạnh đầu để cách đều: chen giữa hai khối, hoặc nối tiếp một khoảng cách đã có. */
function spacingStarts(row: readonly Bounds[], size: number, axis: Axis): number[] {
  return gapsOf(row, axis).flatMap(({ previous, next, size: gap }) => [
    next[END[axis]] + gap,
    previous[START[axis]] - gap - size,
    ...(gap >= size ? [previous[END[axis]] + (gap - size) / 2] : []),
  ]);
}

/** Gần nhất thắng; bằng nhau thì tâm > cạnh > cách đều, rồi tới khối ở gần hơn. */
function pick(
  candidates: readonly Candidate[],
  current: number,
  held: number | null,
  { snap, release }: Thresholds
): number | null {
  // Đang hít: còn trong tầm nhả và điểm đó vẫn còn thì giữ nguyên, không nhảy sang điểm khác.
  if (
    held !== null &&
    Math.abs(held - current) <= release &&
    candidates.some((candidate) => same(candidate.value, held))
  ) {
    return held;
  }
  let best: Candidate | null = null;
  for (const candidate of candidates) {
    const distance = Math.abs(candidate.value - current);
    if (distance > snap) continue;
    const gain = best ? Math.abs(best.value - current) - distance : Infinity;
    const isTie = best !== null && Math.abs(gain) < EPSILON;
    const winsTie =
      isTie && (candidate.priority - best!.priority || candidate.away - best!.away) < 0;
    if ((!isTie && gain > 0) || winsTie) best = candidate;
  }
  return best?.value ?? null;
}

function moveCandidates(
  box: Bounds,
  index: SnapIndex,
  axis: Axis,
  { release }: Thresholds
): Candidate[] {
  const size = sizeOf(box, axis);
  const start = box[START[axis]];
  const features = [
    { offset: 0, kind: "edge" },
    { offset: size / 2, kind: "center" },
    { offset: size, kind: "edge" },
  ] as const;
  const aligned = features.flatMap(({ offset, kind }) =>
    near(index.lines[axis], start + offset, release)
      .filter((line) => line.kind === kind) // cạnh hít cạnh, tâm hít tâm
      .map((line) => ({
        value: line.pos - offset,
        priority: PRIORITY[kind],
        away: apart(box, line.box, OTHER[axis]),
      }))
  );
  const spaced = spacingStarts(rowOf(index, box, axis), size, axis)
    .filter((value) => Math.abs(value - start) <= release)
    .map((value) => ({ value, priority: PRIORITY.spacing, away: 0 }));
  return [...aligned, ...spaced];
}

/** Đường căn hàng đang khớp ở một trục, kéo dài qua mọi khối cùng nằm trên đường đó. */
function alignGuides(box: Bounds, index: SnapIndex, axis: Axis, positions: number[]): Guide[] {
  const cross = OTHER[axis];
  return positions.flatMap((pos): Guide[] => {
    const matched = near(index.lines[axis], pos, EPSILON);
    if (matched.length === 0) return [];
    const boxes = [box, ...matched.map((line) => line.box)];
    return [
      {
        type: "line",
        axis,
        pos,
        from: Math.min(...boxes.map((b) => b[START[cross]])),
        to: Math.max(...boxes.map((b) => b[END[cross]])),
      },
    ];
  });
}

/** Các khoảng cách bằng với khoảng cách sát khối đang kéo (hiện khi có từ hai khoảng trở lên). */
function gapGuides(box: Bounds, index: SnapIndex, axis: Axis): Guide[] {
  const cross = OTHER[axis];
  const row = [...rowOf(index, box, axis), box].sort((a, b) => a[START[axis]] - b[START[axis]]);
  const gaps = gapsOf(row, axis);
  const mine = gaps.filter((gap) => gap.previous === box || gap.next === box);
  const equal = gaps.filter((gap) => mine.some((own) => same(own.size, gap.size)));
  if (equal.length < 2) return [];
  return equal.map(({ previous, next, size }) => ({
    type: "gap",
    axis,
    from: previous[END[axis]],
    to: next[START[axis]],
    at:
      (Math.max(previous[START[cross]], next[START[cross]]) +
        Math.min(previous[END[cross]], next[END[cross]])) /
      2,
    size,
  }));
}

export function moveGuides(box: Bounds, index: SnapIndex): Guide[] {
  return (["x", "y"] as const).flatMap((axis) => [
    ...alignGuides(box, index, axis, [box[START[axis]], centerOf(box, axis), box[END[axis]]]),
    ...gapGuides(box, index, axis),
  ]);
}

/** Kéo di chuyển: trả về độ chỉnh cho khung bao đang kéo. */
export function snapMove(
  box: Bounds,
  index: SnapIndex,
  thresholds: Thresholds,
  hold: SnapHold = NO_HOLD
): { dx: number; dy: number; hold: SnapHold } {
  const solve = (axis: Axis) => {
    const start = box[START[axis]];
    const value = pick(moveCandidates(box, index, axis, thresholds), start, hold[axis], thresholds);
    return { value, delta: value === null ? 0 : value - start };
  };
  const x = solve("x");
  const y = solve("y");
  return { dx: x.delta, dy: y.delta, hold: { x: x.value, y: y.value } };
}

/** Cạnh đang được kéo trên mỗi trục; `null` nếu trục đó không đổi cỡ. */
export interface ResizeEdges {
  x: "left" | "right" | null;
  y: "top" | "bottom" | null;
}

const OPPOSITE = { left: "right", right: "left", top: "bottom", bottom: "top" } as const;

/** Đổi cỡ: cạnh đang kéo hít theo cạnh/tâm, hoặc để rộng/cao bằng khối khác. */
export function snapResize(
  box: Bounds,
  edges: ResizeEdges,
  index: SnapIndex,
  thresholds: Thresholds,
  hold: SnapHold = NO_HOLD
): { box: Bounds; hold: SnapHold; guides: Guide[] } {
  const result = { ...box };
  const next: SnapHold = { x: null, y: null };
  for (const axis of ["x", "y"] as const) {
    const edge = edges[axis];
    if (!edge) continue;
    const current = box[edge];
    const fixed = box[OPPOSITE[edge]];
    const sign = current >= fixed ? 1 : -1;
    const candidates: Candidate[] = [
      ...near(index.lines[axis], current, thresholds.release).map((line) => ({
        value: line.pos,
        priority: PRIORITY[line.kind],
        away: apart(box, line.box, OTHER[axis]),
      })),
      ...index.boxes[axis].map((other) => ({
        value: fixed + sign * sizeOf(other, axis),
        priority: PRIORITY.spacing,
        away: apart(box, other, OTHER[axis]),
      })),
    ].filter((candidate) => (candidate.value - fixed) * sign > 0);
    const value = pick(candidates, current, hold[axis], thresholds);
    if (value === null) continue;
    result[edge] = value;
    next[axis] = value;
  }
  return { box: result, hold: next, guides: resizeGuides(result, edges, index) };
}

function resizeGuides(box: Bounds, edges: ResizeEdges, index: SnapIndex): Guide[] {
  return (["x", "y"] as const).flatMap((axis): Guide[] => {
    const edge = edges[axis];
    if (!edge) return [];
    const size = sizeOf(box, axis);
    const cross = OTHER[axis];
    // Khối cùng cỡ: đánh dấu cỡ của nó và của khối đang kéo.
    const twin = index.boxes[axis].find((other) => same(sizeOf(other, axis), size));
    const marks: Guide[] = twin
      ? [box, twin].map((each) => ({
          type: "gap",
          axis,
          from: each[START[axis]],
          to: each[END[axis]],
          at: each[START[cross]],
          size,
        }))
      : [];
    return [...alignGuides(box, index, axis, [box[edge]]), ...marks];
  });
}
