import { refOf } from "./membership";
import type { ShapeNode } from "@fsd/contract";
import { nodeBounds, type Bounds } from "./frame";
import { isEllipseShape } from "./shapes";
import { isClear, routeAround, segmentCrosses, type WireEnd } from "./wireRouting";

/**
 * Dây nối. Contract v1 chưa có loại khối này nên dùng quy ước: node `rect` mảnh, `x, y` là đầu
 * đầu tiên, `width` là độ dài, `rotation` là hướng; `text` chứa khối được nối và nhãn (JSON).
 */
export type ConnectorCap = "none" | "arrow" | "triangle" | "crow";
export type ConnectorSide = "from" | "to";
/** Không ghi là đường thẳng. */
const ROUTES = ["curve", "elbow", "rounded", "arc", "loop", "poly", "isometric", "er"] as const;
export type ConnectorRoute = (typeof ROUTES)[number];
/** Kiểu đường ra/vào giữa cạnh khối; còn lại ngắm theo tâm như đường thẳng. */
const SIDE_ROUTES: readonly ConnectorRoute[] = ["curve", "elbow", "rounded", "er"];
/** Điểm gấp của "poly": [dọc, ngang] theo tỉ lệ đoạn nối tâm hai đầu, nên đi theo khối. */
export type Via = [number, number];
type Axis = "x" | "y";

export interface ConnectorEnd {
  /** groupId của component, hoặc id của khối đơn. null = đầu dây tự do. */
  ref: string | null;
  /** Điểm bắt cố định trên viền (0–15). Không ghi thì dây tự chọn chỗ trên viền. */
  port?: number;
  /** "crow": ký hiệu chân quạ lấy theo bản số ghi trong nhãn, ví dụ "0,n". */
  cap: ConnectorCap;
  label: string;
}

export interface Connector {
  from: ConnectorEnd;
  to: ConnectorEnd;
  label: string;
  route?: ConnectorRoute;
  via?: Via[];
  /** Đoạn giữa của dây vuông góc bị kéo lệch khỏi chính giữa bao nhiêu px. */
  bend?: number;
}

export interface Point {
  x: number;
  y: number;
}

export interface ConnectorGeometry extends Point {
  length: number;
  rotation: number;
  /** Hướng ra/vào khối của dây cong, dây gấp. Không ghi thì suy từ hai đầu. */
  axis?: Axis;
  /** Hướng vào khối đích, khi khác `axis` (dây vuông góc thành hình chữ L). */
  toAxis?: Axis;
  /** Điểm gấp của "poly" trên canvas. */
  via?: Point[];
  bend?: number;
  /** Các điểm gấp giữa hai đầu khi dây phải đi vòng để né khối. */
  path?: Point[];
}

export interface Shift {
  ids: ReadonlySet<string>;
  dx: number;
  dy: number;
}

export interface EndpointOverride {
  side: ConnectorSide;
  point: Point;
  ref: string | null;
  port?: number;
}

const PREFIX = "@connector:";
const MIN_LENGTH = 1;
/** Hai khối phải đối diện nhau ít nhất nửa cạnh ngắn hơn thì dây mới đi thẳng ngang/dọc. */
const STRAIGHT_OVERLAP_RATIO = 0.5;
const SNAP_PADDING = 8;
/** Đầu dây cách một điểm bắt trong tầm này thì dính vào điểm đó. */
const PORT_SNAP = 12;
const PORTS_PER_SIDE = 4;
export const PORT_COUNT = PORTS_PER_SIDE * 4;
const CAPS: readonly unknown[] = ["none", "arrow", "triangle", "crow"];

const EMPTY_END: ConnectorEnd = { ref: null, cap: "none", label: "" };

export type ConnectorNode = ShapeNode & { kind: "rect"; text: string };

export function isConnector(node: ShapeNode | undefined): node is ConnectorNode {
  return node?.kind === "rect" && Boolean(node.text?.startsWith(PREFIX));
}

export function writeConnector(connector: Connector): string {
  return PREFIX + JSON.stringify(connector);
}

function readVia(value: unknown): Via[] {
  if (!Array.isArray(value)) return [];
  return value.filter(
    (item): item is Via => Array.isArray(item) && item.length === 2 && item.every(Number.isFinite)
  );
}

function readEnd(value: unknown): ConnectorEnd {
  if (typeof value !== "object" || value === null) return EMPTY_END;
  const { ref, cap, label, port } = value as Record<string, unknown>;
  const isPort = Number.isInteger(port) && Number(port) >= 0 && Number(port) < PORT_COUNT;
  return {
    ref: typeof ref === "string" ? ref : null,
    ...(typeof ref === "string" && isPort && { port: port as number }),
    cap: CAPS.includes(cap) ? (cap as ConnectorCap) : "none",
    label: typeof label === "string" ? label : "",
  };
}

/** Dữ liệu hỏng thì coi như dây trơn, không nối vào đâu. */
export function readConnector(node: ShapeNode): Connector {
  try {
    const raw = JSON.parse((node.text ?? "").slice(PREFIX.length)) as Record<string, unknown>;
    return {
      from: readEnd(raw.from),
      to: readEnd(raw.to),
      label: typeof raw.label === "string" ? raw.label : "",
      ...(ROUTES.includes(raw.route as ConnectorRoute) && { route: raw.route as ConnectorRoute }),
      ...(raw.route === "poly" && { via: readVia(raw.via) }),
      ...(Number.isFinite(raw.bend) && raw.bend !== 0 && { bend: raw.bend as number }),
    };
  } catch {
    return { from: EMPTY_END, to: EMPTY_END, label: "" };
  }
}

export { refOf };

/** Gom khối theo component để tra nhanh phần tử mà dây đang nối. */
export function indexByRef(nodes: Iterable<ShapeNode>): Map<string, ShapeNode[]> {
  const index = new Map<string, ShapeNode[]>();
  const byId = new Map<string, ShapeNode[]>();
  for (const node of nodes) {
    if (isConnector(node)) continue;
    const ref = refOf(node);
    const parts = index.get(ref);
    if (parts) parts.push(node);
    else index.set(ref, [node]);
    byId.set(node.id, [node]);
  }
  // Khối đã gom nhóm vẫn tra được theo id, để dây đang bám vào nó không bị tuột.
  const get = index.get.bind(index);
  index.get = (ref) => get(ref) ?? byId.get(ref);
  return index;
}

interface Target extends Bounds {
  ellipse: boolean;
}

function targetOf(parts: ShapeNode[] | undefined, shift?: Shift | null): Target | null {
  if (!parts || parts.length === 0) return null;
  const bounds = parts.map(nodeBounds);
  const moved = shift?.ids.has(parts[0].id) ? shift : null;
  const dx = moved?.dx ?? 0;
  const dy = moved?.dy ?? 0;
  return {
    left: Math.min(...bounds.map((b) => b.left)) + dx,
    top: Math.min(...bounds.map((b) => b.top)) + dy,
    right: Math.max(...bounds.map((b) => b.right)) + dx,
    bottom: Math.max(...bounds.map((b) => b.bottom)) + dy,
    ellipse: parts.length === 1 && isEllipseShape(parts[0]),
  };
}

/** Dây dừng ở phần hình, không dừng ở khung chữ trong suốt (nhãn dưới chân tác nhân). */
function solidParts(parts: ShapeNode[] | undefined): ShapeNode[] | undefined {
  const solid = parts?.filter((part) => part.kind !== "text");
  return solid && solid.length > 0 ? solid : parts;
}

const centerOf = (target: Bounds): Point => ({
  x: (target.left + target.right) / 2,
  y: (target.top + target.bottom) / 2,
});

/** Điểm trên viền khi đi từ `inside` (trong khối) về phía `toward`. */
function borderPoint(target: Target, inside: Point, toward: Point): Point {
  const dx = toward.x - inside.x;
  const dy = toward.y - inside.y;
  if (dx === 0 && dy === 0) return inside;
  if (target.ellipse) {
    const center = centerOf(target);
    const rx = (target.right - target.left) / 2;
    const ry = (target.bottom - target.top) / 2;
    const px = inside.x - center.x;
    const py = inside.y - center.y;
    const a = (dx / rx) ** 2 + (dy / ry) ** 2;
    const b = 2 * ((px * dx) / rx ** 2 + (py * dy) / ry ** 2);
    const c = (px / rx) ** 2 + (py / ry) ** 2 - 1;
    const t = (-b + Math.sqrt(Math.max(0, b * b - 4 * a * c))) / (2 * a);
    return { x: inside.x + dx * t, y: inside.y + dy * t };
  }
  const tx = dx > 0 ? (target.right - inside.x) / dx : dx < 0 ? (target.left - inside.x) / dx : 1e9;
  const ty = dy > 0 ? (target.bottom - inside.y) / dy : dy < 0 ? (target.top - inside.y) / dy : 1e9;
  const t = Math.min(tx, ty);
  return { x: inside.x + dx * t, y: inside.y + dy * t };
}

/** Điểm ngắm trong mỗi khối: ưu tiên dây đi thẳng ngang hoặc dọc khi hai khối đối diện nhau. */
function aimPoints(a: Bounds, b: Bounds): [Point, Point] {
  const ca = centerOf(a);
  const cb = centerOf(b);
  const top = Math.max(a.top, b.top);
  const bottom = Math.min(a.bottom, b.bottom);
  const minHeight = Math.min(a.bottom - a.top, b.bottom - b.top);
  if (
    bottom - top >= minHeight * STRAIGHT_OVERLAP_RATIO &&
    (a.right <= b.left || b.right <= a.left)
  ) {
    const y = (top + bottom) / 2;
    return [
      { x: ca.x, y },
      { x: cb.x, y },
    ];
  }
  const left = Math.max(a.left, b.left);
  const right = Math.min(a.right, b.right);
  const minWidth = Math.min(a.right - a.left, b.right - b.left);
  if (
    right - left >= minWidth * STRAIGHT_OVERLAP_RATIO &&
    (a.bottom <= b.top || b.bottom <= a.top)
  ) {
    const x = (left + right) / 2;
    return [
      { x, y: ca.y },
      { x, y: cb.y },
    ];
  }
  return [ca, cb];
}

/** Hai khối cách nhau theo chiều nào xa hơn thì dây ra/vào theo chiều đó. */
function axisBetween(a: Bounds, b: Bounds): Axis {
  const gapX = Math.max(b.left - a.right, a.left - b.right);
  const gapY = Math.max(b.top - a.bottom, a.top - b.bottom);
  return gapX >= gapY ? "x" : "y";
}

/** Giữa cạnh của khối, phía quay về `toward`. */
function sidePoint(target: Bounds, axis: Axis, toward: Point): Point {
  const center = centerOf(target);
  if (axis === "x") {
    return { x: toward.x >= center.x ? target.right : target.left, y: center.y };
  }
  return { x: center.x, y: toward.y >= center.y ? target.bottom : target.top };
}

const boxAt = ({ x, y }: Point): Bounds => ({ left: x, top: y, right: x, bottom: y });

/** Đoạn làm mốc cho điểm gấp. Hai đầu trùng nhau thì lấy một đoạn ngang cố định. */
type Reference = [Point, Point];
const FALLBACK_SPAN = 100;

function spanOf([a, b]: Reference): Point {
  const span = { x: b.x - a.x, y: b.y - a.y };
  return Math.hypot(span.x, span.y) < 1 ? { x: FALLBACK_SPAN, y: 0 } : span;
}

export function toVia(point: Point, reference: Reference): Via {
  const span = spanOf(reference);
  const dx = point.x - reference[0].x;
  const dy = point.y - reference[0].y;
  const square = span.x ** 2 + span.y ** 2;
  return [(dx * span.x + dy * span.y) / square, (dy * span.x - dx * span.y) / square];
}

function fromVia([along, across]: Via, reference: Reference): Point {
  const span = spanOf(reference);
  return {
    x: reference[0].x + span.x * along - span.y * across,
    y: reference[0].y + span.y * along + span.x * across,
  };
}

/**
 * 16 điểm chia đều viền, theo chiều kim đồng hồ từ góc trên-trái (mỗi cạnh 4 đoạn bằng nhau).
 * Hình elip chia đều theo góc, cùng thứ tự: điểm 2 luôn là giữa cạnh trên.
 */
function portPoint(target: Target, port: number): Point {
  const { left, top, right, bottom } = target;
  if (target.ellipse) {
    const center = centerOf(target);
    const angle = -0.75 * Math.PI + (port * 2 * Math.PI) / PORT_COUNT;
    return {
      x: center.x + ((right - left) / 2) * Math.cos(angle),
      y: center.y + ((bottom - top) / 2) * Math.sin(angle),
    };
  }
  const step = (port % PORTS_PER_SIDE) / PORTS_PER_SIDE;
  const x = (right - left) * step;
  const y = (bottom - top) * step;
  return [
    { x: left + x, y: top },
    { x: right, y: top + y },
    { x: right - x, y: bottom },
    { x: left, y: bottom - y },
  ][Math.floor(port / PORTS_PER_SIDE)];
}

/** Đoạn đi từ `point` trên viền về phía `toward` có chui vào trong khối không. */
function entersShape(target: Target, point: Point, toward: Point): boolean {
  const dx = toward.x - point.x;
  const dy = toward.y - point.y;
  const slack = 1e-6;
  if (target.ellipse) {
    const center = centerOf(target);
    const rx = (target.right - target.left) / 2;
    const ry = (target.bottom - target.top) / 2;
    return ((point.x - center.x) * dx) / rx ** 2 + ((point.y - center.y) * dy) / ry ** 2 < -slack;
  }
  // Hình chữ nhật: chui vào khi hướng đi quay vào trong so với mọi cạnh chứa điểm đó.
  const isInward = [
    Math.abs(point.x - target.left) < slack && dx > slack,
    Math.abs(point.x - target.right) < slack && dx < -slack,
    Math.abs(point.y - target.top) < slack && dy > slack,
    Math.abs(point.y - target.bottom) < slack && dy < -slack,
  ];
  const isOnSide = [
    Math.abs(point.x - target.left) < slack,
    Math.abs(point.x - target.right) < slack,
    Math.abs(point.y - target.top) < slack,
    Math.abs(point.y - target.bottom) < slack,
  ];
  return isOnSide.every((on, side) => !on || isInward[side]);
}

/**
 * Điểm bắt thực sự dùng khi vẽ: nếu dây phải xuyên qua khối thì chuyển sang điểm đối xứng ở phía
 * bên kia. Điểm người dùng chọn vẫn được lưu, nên khối quay lại chỗ cũ thì dây cũng quay lại.
 */
function clearPort(target: Target, port: number, toward: Point): number {
  // Lật trên-dưới, lật trái-phải, rồi đối xứng qua tâm.
  const candidates = [port, 12 - port, 4 - port, port + 8].map(
    (item) => (item + PORT_COUNT) % PORT_COUNT
  );
  const clear = candidates.find((item) => !entersShape(target, portPoint(target, item), toward));
  return clear ?? port;
}

/** Điểm giữa cạnh quyết định dây ra ngang hay dọc; ở góc thì không. */
function portAxis(port: number | undefined): Axis | undefined {
  if (port === undefined || port % PORTS_PER_SIDE === 0) return undefined;
  return Math.floor(port / PORTS_PER_SIDE) % 2 === 0 ? "y" : "x";
}

export function geometryBetween(from: Point, to: Point): ConnectorGeometry {
  const length = Math.hypot(to.x - from.x, to.y - from.y);
  return {
    x: from.x,
    y: from.y,
    length: Math.max(MIN_LENGTH, length),
    rotation: (Math.atan2(to.y - from.y, to.x - from.x) * 180) / Math.PI,
  };
}

export function endPoints(geometry: ConnectorGeometry): Record<ConnectorSide, Point> {
  const angle = (geometry.rotation * Math.PI) / 180;
  return {
    from: { x: geometry.x, y: geometry.y },
    to: {
      x: geometry.x + Math.cos(angle) * geometry.length,
      y: geometry.y + Math.sin(angle) * geometry.length,
    },
  };
}

/** Vị trí dây theo khối đang nối, kể cả khi khối đang được kéo (`shift`) hoặc kéo đầu dây. */
const BENDABLE: readonly ConnectorRoute[] = ["elbow", "rounded"];

export function resolveGeometry(
  node: ShapeNode,
  index: Map<string, ShapeNode[]>,
  options: Parameters<typeof resolveEnds>[2] & { bend?: number | null } = {}
): ConnectorGeometry {
  const resolved = resolveEnds(node, index, options);
  const { route, bend: stored } = readConnector(node);
  const bend = options.bend ?? stored;
  const geometry = route && BENDABLE.includes(route) && bend ? { ...resolved, bend } : resolved;
  // "poly" đi theo đúng các điểm người dùng đặt; đường thẳng giữ nguyên là đường thẳng.
  return route && route !== "poly" ? avoidBlocks(geometry, route, node, index, options) : geometry;
}

/** Chỗ tìm khối cản đường: trong hộp bao hai đầu, nới thêm chừng này. */
const CORRIDOR = 60;
const MAX_OBSTACLES = 8;
const obstacleCache = new WeakMap<Map<string, ShapeNode[]>, (Target & { id: string })[]>();

/** Mọi khối dây phải né: bỏ qua frame, chữ trơn, đường kẻ mảnh và khối ẩn. */
function obstaclesIn(index: Map<string, ShapeNode[]>) {
  let all = obstacleCache.get(index);
  if (all) return all;
  all = [];
  for (const parts of index.values()) {
    if (parts.some((part) => part.kind === "frame" || !part.visible)) continue;
    if (parts.every((part) => part.kind === "text")) continue;
    const target = targetOf(solidParts(parts));
    if (!target || Math.min(target.right - target.left, target.bottom - target.top) <= 2) continue;
    all.push({ ...target, id: parts[0].id });
  }
  obstacleCache.set(index, all);
  return all;
}

const contains = (box: Bounds, { x, y }: Point) =>
  x > box.left && x < box.right && y > box.top && y < box.bottom;

const overlaps = (a: Bounds, b: Bounds) =>
  a.left < b.right && a.right > b.left && a.top < b.bottom && a.bottom > b.top;

function obstaclesNear(
  from: WireEnd,
  to: WireEnd,
  index: Map<string, ShapeNode[]>,
  shift: Shift | null | undefined
): Bounds[] {
  const boxes = [from.box ?? boxAt(from.point), to.box ?? boxAt(to.point)];
  const corridor = {
    left: Math.min(boxes[0].left, boxes[1].left) - CORRIDOR,
    top: Math.min(boxes[0].top, boxes[1].top) - CORRIDOR,
    right: Math.max(boxes[0].right, boxes[1].right) + CORRIDOR,
    bottom: Math.max(boxes[0].bottom, boxes[1].bottom) + CORRIDOR,
  };
  const middle = centerOf(corridor);
  return obstaclesIn(index)
    .map(({ id, left, top, right, bottom }) => {
      const dx = shift?.ids.has(id) ? shift.dx : 0;
      const dy = shift?.ids.has(id) ? shift.dy : 0;
      return { left: left + dx, top: top + dy, right: right + dx, bottom: bottom + dy };
    })
    .filter(
      (box) =>
        overlaps(box, corridor) &&
        // Khung chứa một đầu dây, hoặc chính khối ở hai đầu, thì không phải vật cản.
        !contains(box, from.point) &&
        !contains(box, to.point) &&
        ![from.box, to.box].some((own) => own && overlaps(box, own))
    )
    .sort((a, b) => {
      const gap = (box: Bounds) =>
        Math.hypot(centerOf(box).x - middle.x, centerOf(box).y - middle.y);
      return gap(a) - gap(b);
    })
    .slice(0, MAX_OBSTACLES);
}

const ELLIPSE_INSET = 0.16;
const shrink = (box: Bounds, x: number, y: number): Bounds => ({
  left: box.left + x,
  top: box.top + y,
  right: box.right - x,
  bottom: box.bottom - y,
});

/** Đường vẽ mặc định đâm vào khối thì thay bằng đường đi vòng. */
function avoidBlocks(
  geometry: ConnectorGeometry,
  route: ConnectorRoute,
  node: ShapeNode,
  index: Map<string, ShapeNode[]>,
  options: Parameters<typeof resolveEnds>[2] = {}
): ConnectorGeometry {
  const connector = readConnector(node);
  const points = endPoints(geometry);
  const endOf = (side: ConnectorSide): WireEnd => {
    const ref = options.override?.side === side ? options.override.ref : connector[side].ref;
    const target = ref ? targetOf(solidParts(index.get(ref)), options.shift) : null;
    return { point: points[side], box: target, ellipse: target?.ellipse };
  };
  const from = endOf("from");
  const to = endOf("to");
  if (!from.box && !to.box) return geometry;
  const isEndsOnly = route === "arc" || route === "isometric";
  const obstacles = isEndsOnly ? [] : obstaclesNear(from, to, index, options.shift);

  const drawn = routePath(geometry, route);
  const radians = (geometry.rotation * Math.PI) / 180;
  const cos = Math.cos(radians);
  const sin = Math.sin(radians);
  const world = ({ x, y }: Point) => ({
    x: geometry.x + x * cos - y * sin,
    y: geometry.y + x * sin + y * cos,
  });
  let isGood: boolean;
  if (route === "elbow" || route === "rounded" || route === "er") {
    isGood = isClear(drawn.points.map(world), from, to, obstacles);
  } else {
    // Đường cong, đường xiên: dò trên đường đã chia nhỏ. Điểm bắt trên elip nằm lọt trong hộp
    // bao nên với chính khối elip ở hai đầu chỉ xét phần ruột.
    const flat = drawn.flat.map(world);
    const solid = [
      ...obstacles.map((box) => shrink(box, 1, 1)),
      ...[from, to].flatMap(({ box, ellipse }) => {
        if (!box) return [];
        const x = ellipse ? (box.right - box.left) * ELLIPSE_INSET : 2;
        const y = ellipse ? (box.bottom - box.top) * ELLIPSE_INSET : 2;
        return [shrink(box, x, y)];
      }),
    ];
    isGood = flat
      .slice(1)
      .every((point, i) => solid.every((box) => !segmentCrosses(flat[i], point, box)));
  }
  if (isGood) return geometry;
  const routed = routeAround(from, to, obstacles);
  return { ...geometry, path: routed.slice(1, -1) };
}

/** Chỗ nắm để kéo đoạn giữa; null nếu dây không có đoạn giữa (khác kiểu, hoặc hình chữ L). */
export function bendHandle(
  geometry: ConnectorGeometry,
  route: ConnectorRoute | undefined
): { point: Point; axis: "x" | "y" } | null {
  if (!route || !BENDABLE.includes(route) || geometry.path) return null;
  const { from, to } = endPoints(geometry);
  const axis = geometry.axis ?? (Math.abs(to.x - from.x) >= Math.abs(to.y - from.y) ? "x" : "y");
  if (geometry.toAxis && geometry.toAxis !== axis) return null;
  const point = { x: (from.x + to.x) / 2, y: (from.y + to.y) / 2 };
  point[axis] += geometry.bend ?? 0;
  return { point, axis };
}

function resolveEnds(
  node: ShapeNode,
  index: Map<string, ShapeNode[]>,
  options: {
    shift?: Shift | null;
    override?: EndpointOverride | null;
    via?: Via[] | null;
  } = {}
): ConnectorGeometry {
  const { shift, override } = options;
  const connector = readConnector(node);
  const stored = endPoints({
    x: node.x,
    y: node.y,
    length: node.width,
    rotation: node.rotation,
  });
  const selfShift = shift?.ids.has(node.id) ? shift : null;
  const resolve = (side: ConnectorSide) => {
    const ref = override?.side === side ? override.ref : connector[side].ref;
    const target = ref ? targetOf(solidParts(index.get(ref)), shift) : null;
    const free =
      override?.side === side
        ? override.point
        : { x: stored[side].x + (selfShift?.dx ?? 0), y: stored[side].y + (selfShift?.dy ?? 0) };
    const port = override?.side === side ? override.port : connector[side].port;
    const fixed = target && port !== undefined ? portPoint(target, port) : null;
    return { target, free, port: fixed ? port : undefined, fixed };
  };
  let from = resolve("from");
  let to = resolve("to");
  const { route } = connector;
  const isSelf = connector.from.ref !== null && connector.from.ref === connector.to.ref;
  if (!isSelf) {
    const viaPoints = route === "poly" ? (options.via ?? connector.via ?? []) : [];
    const reference = referenceOf(from, to);
    const aim = ({ target, free, fixed }: typeof from) =>
      fixed ?? (target ? centerOf(target) : free);
    const unblock = (end: typeof from, toward: Point) => {
      if (!end.target || end.port === undefined) return end;
      const port = clearPort(end.target, end.port, toward);
      return { ...end, port, fixed: portPoint(end.target, port) };
    };
    const first = viaPoints[0];
    const last = viaPoints[viaPoints.length - 1];
    from = unblock(from, first ? fromVia(first, reference) : aim(to));
    to = unblock(to, last ? fromVia(last, reference) : aim(from));
  }
  if (route === "poly") {
    const reference = referenceOf(from, to);
    const via = (options.via ?? connector.via ?? []).map((item) => fromVia(item, reference));
    const [a, b] = reference;
    const start = from.fixed ?? (from.target ? borderPoint(from.target, a, via[0] ?? b) : a);
    const end = to.fixed ?? (to.target ? borderPoint(to.target, b, via[via.length - 1] ?? a) : b);
    return { ...geometryBetween(start, end), via };
  }
  if (from.fixed || to.fixed) {
    const isSideRoute = Boolean(route && SIDE_ROUTES.includes(route));
    /** Đầu không bắt điểm cố định tự chọn chỗ trên viền, hướng về đầu kia. */
    const auto = ({ target, free }: typeof from, toward: Point) => {
      if (!target) return free;
      return isSideRoute
        ? sidePoint(target, axisBetween(target, boxAt(toward)), toward)
        : borderPoint(target, centerOf(target), toward);
    };
    const aim = ({ target, free, fixed }: typeof from) =>
      fixed ?? (target ? centerOf(target) : free);
    const start = from.fixed ?? auto(from, aim(to));
    const end = to.fixed ?? auto(to, aim(from));
    const geometry = geometryBetween(start, end);
    if (!isSideRoute) return geometry;
    const axis = portAxis(from.port) ?? portAxis(to.port) ?? axisBetween(boxAt(start), boxAt(end));
    return { ...geometry, axis, toAxis: portAxis(to.port) ?? axis };
  }
  if (route && isSelf && !override && from.target) {
    // Ra cạnh phải, vào cạnh trên: vòng ôm góc trên bên phải của khối.
    const { left, top, right, bottom } = from.target;
    const center = centerOf(from.target);
    return geometryBetween(
      borderPoint(from.target, center, { x: right, y: top + (bottom - top) / 4 }),
      borderPoint(from.target, center, { x: right - (right - left) / 4, y: top })
    );
  }
  if (route && SIDE_ROUTES.includes(route) && (from.target || to.target)) {
    const a = from.target ?? boxAt(from.free);
    const b = to.target ?? boxAt(to.free);
    const axis = axisBetween(a, b);
    const start = from.target ? sidePoint(a, axis, centerOf(b)) : from.free;
    const end = to.target ? sidePoint(b, axis, centerOf(a)) : to.free;
    return { ...geometryBetween(start, end), axis };
  }
  if (from.target && to.target) {
    const [a, b] = aimPoints(from.target, to.target);
    return geometryBetween(borderPoint(from.target, a, b), borderPoint(to.target, b, a));
  }
  if (from.target) {
    return geometryBetween(borderPoint(from.target, centerOf(from.target), to.free), to.free);
  }
  if (to.target) {
    return geometryBetween(from.free, borderPoint(to.target, centerOf(to.target), from.free));
  }
  return geometryBetween(from.free, to.free);
}

interface ResolvedEnd {
  target: Target | null;
  free: Point;
}

/** Mốc của điểm gấp: tâm khối được nối, hoặc đầu dây tự do. Không phụ thuộc điểm gấp. */
function referenceOf(from: ResolvedEnd, to: ResolvedEnd): Reference {
  return [
    from.target ? centerOf(from.target) : from.free,
    to.target ? centerOf(to.target) : to.free,
  ];
}

export function viaReference(node: ShapeNode, index: Map<string, ShapeNode[]>): Reference {
  const connector = readConnector(node);
  const stored = endPoints({ x: node.x, y: node.y, length: node.width, rotation: node.rotation });
  const resolve = (side: ConnectorSide): ResolvedEnd => {
    const { ref } = connector[side];
    return {
      target: ref ? targetOf(solidParts(index.get(ref))) : null,
      free: stored[side],
    };
  };
  return referenceOf(resolve("from"), resolve("to"));
}

/** Component trên cùng nằm dưới điểm thả; bỏ qua frame, dây khác và đường kẻ mảnh. */
export function findTargetAt(
  point: Point,
  nodes: Iterable<ShapeNode>,
  excludeRef: string | null = null
): string | null {
  let best: { ref: string; zIndex: number } | null = null;
  for (const [ref, parts] of indexByRef(nodes)) {
    if (ref === excludeRef || parts.some((part) => part.kind === "frame" || !part.visible))
      continue;
    const target = targetOf(parts);
    if (!target || Math.min(target.right - target.left, target.bottom - target.top) <= 2) continue;
    const inside =
      point.x >= target.left - SNAP_PADDING &&
      point.x <= target.right + SNAP_PADDING &&
      point.y >= target.top - SNAP_PADDING &&
      point.y <= target.bottom + SNAP_PADDING;
    const zIndex = Math.max(...parts.map((part) => part.zIndex));
    if (inside && (!best || zIndex > best.zIndex)) best = { ref, zIndex };
  }
  return best?.ref ?? null;
}

/** 16 điểm bắt dây của component `ref`. */
export function portsOf(ref: string, nodes: Iterable<ShapeNode>): Point[] {
  const target = targetOf(solidParts(indexByRef(nodes).get(ref)));
  if (!target) return [];
  return Array.from({ length: PORT_COUNT }, (_, port) => portPoint(target, port));
}

/** Điểm bắt gần `point` nhất trong tầm; thả giữa khối thì không bắt điểm nào. */
export function nearestPort(
  ref: string,
  point: Point,
  nodes: Iterable<ShapeNode>
): number | undefined {
  let best: number | undefined;
  let reach = PORT_SNAP;
  portsOf(ref, nodes).forEach((port, i) => {
    const distance = Math.hypot(port.x - point.x, port.y - point.y);
    if (distance <= reach) [best, reach] = [i, distance];
  });
  return best;
}

export function targetBounds(ref: string, nodes: Iterable<ShapeNode>): Bounds | null {
  return targetOf(indexByRef(nodes).get(ref));
}

/** Nhân bản: dây chỉ giữ liên kết với những khối cũng được nhân bản. */
export function remapConnector(text: string | null | undefined, refs: Map<string, string>) {
  if (!text?.startsWith(PREFIX)) return text;
  const connector = readConnector({ text } as ShapeNode);
  const remap = (end: ConnectorEnd) => ({ ...end, ref: (end.ref && refs.get(end.ref)) ?? null });
  return writeConnector({ ...connector, from: remap(connector.from), to: remap(connector.to) });
}

export interface PlacedPoint extends Point {
  /** Hướng đi của dây tại điểm này (độ), theo chiều from → to. */
  angle: number;
}

export interface RoutePath {
  /** Đỉnh và điểm điều khiển, trong hệ toạ độ mà hai đầu nằm trên trục x. */
  points: Point[];
  /** SVG path của thân dây. */
  data: string;
  from: PlacedPoint;
  to: PlacedPoint;
  /** Đường đã chia nhỏ thành gấp khúc. */
  flat: Point[];
  /** Trung điểm theo chiều dài đường, để đặt nhãn giữa. */
  middle: PlacedPoint;
}

interface Segment {
  command: "L" | "Q" | "C";
  points: Point[];
}

const EPSILON = 0.01;
const CORNER_RADIUS = 12;
/** Dây cong phải đi vòng thì bo góc thật rộng cho vẫn ra dáng đường cong. */
const DETOUR_CURVE_RADIUS = 40;
const LOOP_GAP = 24;
const STUB_LENGTH = 24;
const ARC_BULGE = 0.4;
const ISOMETRIC = Math.PI / 6;
const CURVE_SAMPLES = 16;

const distance = (a: Point, b: Point) => Math.hypot(a.x - b.x, a.y - b.y);
const isApart = (a: Point, b: Point) => distance(a, b) > EPSILON;
const angleOf = (a: Point, b: Point) => (Math.atan2(b.y - a.y, b.x - a.x) * 180) / Math.PI;
const mix = (a: Point, b: Point, t: number) => ({
  x: a.x + (b.x - a.x) * t,
  y: a.y + (b.y - a.y) * t,
});

const lines = (points: Point[]): Segment[] =>
  points.slice(1).map((point) => ({ command: "L", points: [point] }));

/** Đường gấp khúc bo tròn các góc. */
function roundedLines(points: Point[], maxRadius = CORNER_RADIUS): Segment[] {
  const path = points.filter((point, i) => i === 0 || isApart(point, points[i - 1]));
  if (path.length < 2) return lines(points);
  const segments: Segment[] = [];
  for (let i = 1; i < path.length - 1; i++) {
    const [before, corner, after] = [path[i - 1], path[i], path[i + 1]];
    const into = distance(before, corner);
    const out = distance(corner, after);
    const radius = Math.min(maxRadius, into / 2, out / 2);
    segments.push(
      { command: "L", points: [mix(corner, before, radius / into)] },
      { command: "Q", points: [corner, mix(corner, after, radius / out)] }
    );
  }
  segments.push({ command: "L", points: [path[path.length - 1]] });
  return segments;
}

/** Các đoạn của đường, tính theo trục màn hình với đầu "from" ở gốc. */
function screenSegments(
  route: ConnectorRoute,
  end: Point,
  axis: Axis,
  toAxis: Axis,
  via: Point[],
  bend: number
): Segment[] {
  const start = { x: 0, y: 0 };
  const { x: dx, y: dy } = end;
  const corner = axis === "x" ? { x: dx, y: 0 } : { x: 0, y: dy };
  const bent = [start, corner, corner, end];
  const straightBends =
    axis === "x"
      ? [start, { x: dx / 2 + bend, y: 0 }, { x: dx / 2 + bend, y: dy }, end]
      : [start, { x: 0, y: dy / 2 + bend }, { x: dx, y: dy / 2 + bend }, end];
  const elbow = axis === toAxis ? straightBends : bent;
  switch (route) {
    case "curve":
      return [{ command: "C", points: elbow.slice(1) }];
    case "elbow":
      return lines(elbow);
    case "rounded":
      return roundedLines(elbow);
    case "er": {
      const stub =
        axis === "x"
          ? { x: Math.sign(dx || 1) * STUB_LENGTH, y: 0 }
          : { x: 0, y: Math.sign(dy || 1) * STUB_LENGTH };
      return lines([start, stub, { x: dx - stub.x, y: dy - stub.y }, end]);
    }
    case "isometric": {
      // Tách quãng đường thành hai đoạn nghiêng +30° và -30° so với phương ngang.
      const along = (dx / Math.cos(ISOMETRIC) + dy / Math.sin(ISOMETRIC)) / 2;
      const corner = { x: along * Math.cos(ISOMETRIC), y: along * Math.sin(ISOMETRIC) };
      return lines([start, corner, end]);
    }
    case "loop": {
      const right = Math.max(0, dx) + LOOP_GAP;
      const top = Math.min(0, dy) - LOOP_GAP;
      return roundedLines([
        start,
        { x: right, y: 0 },
        { x: right, y: top },
        { x: dx, y: top },
        end,
      ]);
    }
    case "poly":
      return lines([start, ...via, end]);
    case "arc": {
      const control = { x: dx / 2 + dy * ARC_BULGE, y: dy / 2 - dx * ARC_BULGE };
      return [{ command: "Q", points: [control, end] }];
    }
  }
}

/** Đường được chia nhỏ thành gấp khúc, để tìm hướng và trung điểm. */
function flatten(start: Point, segments: Segment[]): Point[] {
  const result = [start];
  for (const { command, points } of segments) {
    const from = result[result.length - 1];
    if (command === "L") {
      result.push(points[0]);
      continue;
    }
    for (let i = 1; i <= CURVE_SAMPLES; i++) {
      // De Casteljau: dùng được cho cả đường bậc 2 và bậc 3.
      let level = [from, ...points];
      while (level.length > 1) {
        level = level.slice(1).map((point, j) => mix(level[j], point, i / CURVE_SAMPLES));
      }
      result.push(level[0]);
    }
  }
  return result;
}

function halfway(path: Point[]): Point {
  const lengths = path.slice(1).map((point, i) => distance(path[i], point));
  let left = lengths.reduce((sum, length) => sum + length, 0) / 2;
  for (let i = 0; i < lengths.length; i++) {
    if (left <= lengths[i] && lengths[i] > 0) return mix(path[i], path[i + 1], left / lengths[i]);
    left -= lengths[i];
  }
  return path[0];
}

// Konva không đọc được số dạng 1e-15.
const round = (value: number) => Math.round(value * 1000) / 1000;

export function routePath(geometry: ConnectorGeometry, route?: ConnectorRoute): RoutePath {
  const { length, rotation } = geometry;
  const start = { x: 0, y: 0 };
  const end = { x: length, y: 0 };
  let segments = lines([start, end]);
  if (route && geometry.path) {
    const radians = (rotation * Math.PI) / 180;
    const cos = Math.cos(radians);
    const sin = Math.sin(radians);
    const local = ({ x, y }: Point) => ({
      x: (x - geometry.x) * cos + (y - geometry.y) * sin,
      y: (y - geometry.y) * cos - (x - geometry.x) * sin,
    });
    const path = [start, ...geometry.path.map(local), end];
    if (route === "curve" || route === "arc") segments = roundedLines(path, DETOUR_CURVE_RADIUS);
    else if (route === "rounded" || route === "loop") segments = roundedLines(path);
    else segments = lines(path);
  } else if (route) {
    const radians = (rotation * Math.PI) / 180;
    const cos = Math.cos(radians);
    const sin = Math.sin(radians);
    const delta = { x: cos * length, y: sin * length };
    const axis = geometry.axis ?? (Math.abs(delta.x) >= Math.abs(delta.y) ? "x" : "y");
    const via = (geometry.via ?? []).map(({ x, y }) => ({ x: x - geometry.x, y: y - geometry.y }));
    // Dựng theo trục màn hình rồi mới quay về hệ toạ độ của dây.
    const local = ({ x, y }: Point) => ({ x: x * cos + y * sin, y: y * cos - x * sin });
    segments = screenSegments(
      route,
      delta,
      axis,
      geometry.toAxis ?? axis,
      via,
      geometry.bend ?? 0
    ).map(({ command, points }) => ({
      command,
      points: points.map(local),
    }));
  }
  const vertices = [start, ...segments.flatMap((segment) => segment.points)];
  const flat = flatten(start, segments);
  // Hướng ở hai đầu lấy theo điểm điều khiển: đó là tiếp tuyến đúng của đường cong.
  const afterStart = vertices.find((point) => isApart(point, start)) ?? end;
  const beforeEnd = [...vertices].reverse().find((point) => isApart(point, end)) ?? start;
  const data = segments.map(
    ({ command, points }) => command + points.map(({ x, y }) => `${round(x)} ${round(y)}`).join(" ")
  );
  return {
    points: vertices,
    flat,
    data: `M0 0${data.join("")}`,
    from: { ...start, angle: angleOf(start, afterStart) },
    to: { ...end, angle: angleOf(beforeEnd, end) },
    middle: { ...halfway(flat), angle: 0 },
  };
}

/** Khung bao đường thật sự được vẽ (cong, vòng, gấp), theo toạ độ bản vẽ. */
export function routeBounds(geometry: ConnectorGeometry, route?: ConnectorRoute) {
  const radians = (geometry.rotation * Math.PI) / 180;
  const cos = Math.cos(radians);
  const sin = Math.sin(radians);
  const bounds = { left: Infinity, top: Infinity, right: -Infinity, bottom: -Infinity };
  for (const { x, y } of routePath(geometry, route).points) {
    const worldX = geometry.x + x * cos - y * sin;
    const worldY = geometry.y + x * sin + y * cos;
    bounds.left = Math.min(bounds.left, worldX);
    bounds.top = Math.min(bounds.top, worldY);
    bounds.right = Math.max(bounds.right, worldX);
    bounds.bottom = Math.max(bounds.bottom, worldY);
  }
  return bounds;
}

/** Ký hiệu từng đầu, vẽ tại gốc toạ độ: đặt vào đầu dây rồi xoay theo hướng dây ở đó. */
export function placedCaps(connector: Connector, path: RoutePath) {
  return (["from", "to"] as const).map((side) => ({
    ...path[side],
    ...capPaths({ from: EMPTY_END, to: EMPTY_END, label: "", [side]: connector[side] }, 0),
  }));
}

const CARDINALITY = /^\s*([01])\s*(?:,|\.\.)\s*([1nN*])\s*$/;
/** Mũi tên đặc, đuôi khoét chữ V. */
const ARROW = { length: 10, halfWidth: 5, notch: 7.5 };
const circlePath = (cx: number, r: number) =>
  `M${cx - r} 0a${r} ${r} 0 1 0 ${r * 2} 0a${r} ${r} 0 1 0 ${-r * 2} 0Z`;

/** Đường vẽ (SVG path) của ký hiệu hai đầu, trong hệ toạ độ mà dây nằm dọc trục x từ 0. */
/** `solid` tô bằng màu dây; `closed` tô màu nền (hình rỗng); `open` chỉ có nét. */
export function capPaths(connector: Connector, length: number) {
  let open = "";
  let closed = "";
  let solid = "";
  for (const side of ["from", "to"] as const) {
    const { cap, label } = connector[side];
    const tip = side === "to" ? length : 0;
    const at = (distance: number) => (side === "to" ? tip - distance : tip + distance);
    const bar = (distance: number) => `M${at(distance)} -8V8`;
    if (cap === "arrow") {
      const { length: back, halfWidth, notch } = ARROW;
      solid += `M${tip} 0L${at(back)} ${-halfWidth}L${at(notch)} 0L${at(back)} ${halfWidth}Z`;
    }
    if (cap === "triangle") closed += `M${tip} 0L${at(16)} -9L${at(16)} 9Z`;
    const match = cap === "crow" ? CARDINALITY.exec(label) : null;
    if (!match) continue;
    const many = match[2] !== "1";
    open += many ? `M${tip} -8L${at(14)} 0L${tip} 8` : bar(8);
    if (match[1] === "0") closed += circlePath(at(many ? 19 : 17), 5);
    else open += bar(many ? 18 : 13);
  }
  return { open, closed, solid };
}
