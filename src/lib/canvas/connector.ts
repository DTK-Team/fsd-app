import { refOf } from "./membership";
import type { ShapeNode } from "@drawteam/contract";
import { nodeBounds, type Bounds } from "./frame";
import { ELLIPSE_RADIUS } from "./tokens";

/**
 * Dây nối. Contract v1 chưa có loại khối này nên dùng quy ước: node `rect` mảnh, `x, y` là đầu
 * đầu tiên, `width` là độ dài, `rotation` là hướng; `text` chứa khối được nối và nhãn (JSON).
 */
export type ConnectorCap = "none" | "arrow" | "triangle" | "crow";
export type ConnectorSide = "from" | "to";

export interface ConnectorEnd {
  /** groupId của component, hoặc id của khối đơn. null = đầu dây tự do. */
  ref: string | null;
  /** "crow": ký hiệu chân quạ lấy theo bản số ghi trong nhãn, ví dụ "0,n". */
  cap: ConnectorCap;
  label: string;
}

export interface Connector {
  from: ConnectorEnd;
  to: ConnectorEnd;
  label: string;
}

export interface Point {
  x: number;
  y: number;
}

export interface ConnectorGeometry extends Point {
  length: number;
  rotation: number;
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
}

const PREFIX = "@connector:";
const MIN_LENGTH = 1;
/** Hai khối phải đối diện nhau ít nhất nửa cạnh ngắn hơn thì dây mới đi thẳng ngang/dọc. */
const STRAIGHT_OVERLAP_RATIO = 0.5;
const SNAP_PADDING = 8;
const CAPS: readonly unknown[] = ["none", "arrow", "triangle", "crow"];

const EMPTY_END: ConnectorEnd = { ref: null, cap: "none", label: "" };

export type ConnectorNode = ShapeNode & { kind: "rect"; text: string };

export function isConnector(node: ShapeNode | undefined): node is ConnectorNode {
  return node?.kind === "rect" && Boolean(node.text?.startsWith(PREFIX));
}

export function writeConnector(connector: Connector): string {
  return PREFIX + JSON.stringify(connector);
}

function readEnd(value: unknown): ConnectorEnd {
  if (typeof value !== "object" || value === null) return EMPTY_END;
  const { ref, cap, label } = value as Record<string, unknown>;
  return {
    ref: typeof ref === "string" ? ref : null,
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
    };
  } catch {
    return { from: EMPTY_END, to: EMPTY_END, label: "" };
  }
}

export { refOf };

/** Gom khối theo component để tra nhanh phần tử mà dây đang nối. */
export function indexByRef(nodes: Iterable<ShapeNode>): Map<string, ShapeNode[]> {
  const index = new Map<string, ShapeNode[]>();
  for (const node of nodes) {
    if (isConnector(node)) continue;
    const ref = refOf(node);
    const parts = index.get(ref);
    if (parts) parts.push(node);
    else index.set(ref, [node]);
  }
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
    ellipse: parts.length === 1 && parts[0].style.borderRadius >= ELLIPSE_RADIUS,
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
export function resolveGeometry(
  node: ShapeNode,
  index: Map<string, ShapeNode[]>,
  options: { shift?: Shift | null; override?: EndpointOverride | null } = {}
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
    return { target, free };
  };
  const from = resolve("from");
  const to = resolve("to");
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

const CARDINALITY = /^\s*([01])\s*(?:,|\.\.)\s*([1nN*])\s*$/;
const circlePath = (cx: number, r: number) =>
  `M${cx - r} 0a${r} ${r} 0 1 0 ${r * 2} 0a${r} ${r} 0 1 0 ${-r * 2} 0Z`;

/** Đường vẽ (SVG path) của ký hiệu hai đầu, trong hệ toạ độ mà dây nằm dọc trục x từ 0. */
export function capPaths(connector: Connector, length: number): { open: string; closed: string } {
  let open = "";
  let closed = "";
  for (const side of ["from", "to"] as const) {
    const { cap, label } = connector[side];
    const tip = side === "to" ? length : 0;
    const at = (distance: number) => (side === "to" ? tip - distance : tip + distance);
    const bar = (distance: number) => `M${at(distance)} -8V8`;
    if (cap === "arrow") open += `M${at(12)} -6L${tip} 0L${at(12)} 6`;
    if (cap === "triangle") closed += `M${tip} 0L${at(16)} -9L${at(16)} 9Z`;
    const match = cap === "crow" ? CARDINALITY.exec(label) : null;
    if (!match) continue;
    const many = match[2] !== "1";
    open += many ? `M${tip} -8L${at(14)} 0L${tip} 8` : bar(8);
    if (match[1] === "0") closed += circlePath(at(many ? 19 : 17), 5);
    else open += bar(many ? 18 : 13);
  }
  return { open, closed };
}
