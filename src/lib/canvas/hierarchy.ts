import type { ShapeNode } from "@fsd/contract";
import { isConnector } from "./connector";
import { nodeBounds, type Bounds } from "./frame";
import { bodyOf, freedomOf, isActor, parentRefOf, refOf, withParent } from "./membership";

/** Một khối đơn, cả component ghép, hoặc một phần đã mở khóa của component (con của component đó). */
export interface Unit {
  ref: string;
  /** Lớp trên cùng đứng đầu. */
  nodes: ShapeNode[];
  bounds: Bounds;
  /** Frame, hoặc component có Frame bên trong (Khung hệ thống): tự nhận khối nằm trọn trong nó. */
  isFrame: boolean;
  isConnector: boolean;
  /** Component mà khối này là một phần đã mở khóa. */
  partOf: string | null;
  /** Phần vốn nằm ngoài nền component: không bị cắt hay chặn theo nền. */
  isLoose: boolean;
  parent: Unit | null;
  /** false: cha được suy từ vị trí (Frame), chưa ghi vào dữ liệu. */
  isParentStored: boolean;
  children: Unit[];
}

export type Hierarchy = ReadonlyMap<string, Unit>;

/** Phần tối thiểu luôn còn thấy khi kéo khối ra mép khối cha, để còn chỗ nắm kéo lại. */
const KEEP_VISIBLE = 12;

export const contains = (outer: Bounds, inner: Bounds) =>
  inner.left >= outer.left &&
  inner.top >= outer.top &&
  inner.right <= outer.right &&
  inner.bottom <= outer.bottom;

/** Hộp bao chung của nhiều khối. */
export function boundsOf(nodes: readonly ShapeNode[]): Bounds {
  const boxes = nodes.map(nodeBounds);
  return {
    left: Math.min(...boxes.map((b) => b.left)),
    top: Math.min(...boxes.map((b) => b.top)),
    right: Math.max(...boxes.map((b) => b.right)),
    bottom: Math.max(...boxes.map((b) => b.bottom)),
  };
}

const bottomZ = (unit: Unit) => unit.nodes[unit.nodes.length - 1].zIndex;

const isSystemBoundary = (unit: Unit) =>
  unit.nodes.length > 1 && unit.nodes.some((node) => node.kind === "frame");

/** Frame trong cùng nằm dưới khối và chứa trọn khối. */
export function frameAround(unit: Unit, candidates: Iterable<Unit>): Unit | null {
  let best: Unit | null = null;
  for (const frame of candidates) {
    if (!frame.isFrame || frame === unit || bottomZ(frame) >= bottomZ(unit)) continue;
    if (!contains(frame.bounds, unit.bounds)) continue;
    // Tác nhân đứng ngoài hệ thống: khung nằm trong component không tự nhận.
    if (isSystemBoundary(frame) && unit.nodes.some(isActor)) continue;
    if (!best || bottomZ(frame) > bottomZ(best)) best = frame;
  }
  return best;
}

/** `ancestor` có chứa `unit` (hoặc chính là nó) không. */
export function isWithin(unit: Unit | null, ancestor: Unit): boolean {
  for (let at = unit; at; at = at.parent) if (at === ancestor) return true;
  return false;
}

/** Quan hệ cha con của mọi khối: theo dữ liệu đã ghi, chưa ghi thì theo vị trí trong Frame. */
export function buildHierarchy(nodes: Iterable<ShapeNode>): Hierarchy {
  const units = new Map<string, Unit>();
  const components = new Map<string, ShapeNode[]>();
  for (const node of [...nodes].sort((a, b) => b.zIndex - a.zIndex)) {
    const ref = refOf(node);
    const known = components.get(ref);
    if (known) known.push(node);
    else components.set(ref, [node]);
  }
  for (const [component, parts] of components) {
    const body = bodyOf(parts);
    for (const node of parts) {
      const isApart = node !== body && freedomOf(node) !== undefined;
      const ref = isApart ? node.id : component;
      const known = units.get(ref);
      if (known) {
        known.nodes.push(node);
        continue;
      }
      units.set(ref, {
        ref,
        nodes: [node],
        bounds: nodeBounds(node),
        isFrame: false,
        isConnector: isConnector(node),
        partOf: isApart ? component : null,
        isLoose: freedomOf(node) === "loose" && isApart,
        parent: null,
        isParentStored: false,
        children: [],
      });
    }
  }
  for (const unit of units.values()) {
    if (unit.nodes.length > 1) unit.bounds = boundsOf(unit.nodes);
    unit.isFrame = unit.nodes.some((node) => node.kind === "frame");
  }
  // Chỉ dò trong các frame: dò trong mọi khối thì board vài nghìn khối tốn hàng chục triệu phép so.
  const frames = [...units.values()].filter((unit) => unit.isFrame);
  for (const unit of units.values()) {
    // Các phần của component phải cùng cha; phần vừa đổi khóa có thể chưa ghi cha nên tìm ở mọi phần.
    const stored = unit.partOf ?? unit.nodes.map(parentRefOf).find((ref) => ref !== undefined);
    const parent = stored ? units.get(stored) : undefined;
    unit.isParentStored = stored === "" || parent !== undefined; // cha đã bị xóa: coi như chưa ghi
    const next = unit.isParentStored ? (parent ?? null) : frameAround(unit, frames);
    // Hai người cùng lồng hai khối vào nhau có thể tạo vòng: bỏ quan hệ gây ra vòng.
    unit.parent = isWithin(next, unit) ? null : next;
  }
  for (const unit of units.values()) unit.parent?.children.push(unit);
  return units;
}

/** Khối (hoặc phần đã mở khóa) mà `node` thuộc về. */
export const unitOf = (node: ShapeNode, hierarchy: Hierarchy): Unit | undefined =>
  hierarchy.get(node.id) ?? hierarchy.get(refOf(node));

/** Thêm các khối nằm trong những khối đã cho; bỏ qua khối đang khóa (và những gì nằm trong nó). */
export function withFollowers(ids: readonly string[], nodes: Map<string, ShapeNode>): string[] {
  const hierarchy = buildHierarchy(nodes.values());
  const result = new Set(ids);
  const visit = (unit: Unit) => {
    for (const child of unit.children) {
      if (child.nodes.some((node) => node.locked)) continue;
      for (const node of child.nodes) result.add(node.id);
      visit(child);
    }
  };
  for (const id of ids) {
    const node = nodes.get(id);
    const unit = node && unitOf(node, hierarchy);
    if (unit) visit(unit);
  }
  return [...result];
}

/** Khối mới tạo nằm trọn trong Frame thì ghi luôn Frame đó làm cha. */
export function adoptIntoFrames(created: ShapeNode[], existing: Iterable<ShapeNode>): ShapeNode[] {
  const hierarchy = buildHierarchy([...existing, ...created]);
  return created.map((node) => {
    const unit = hierarchy.get(refOf(node));
    if (!unit?.parent || unit.isParentStored || unit.isConnector) return node;
    return { ...node, groupId: withParent(node, unit.parent.ref) };
  });
}

export interface DragLimits {
  minX: number;
  maxX: number;
  minY: number;
  maxY: number;
}

const NO_LIMITS: DragLimits = {
  minX: -Infinity,
  maxX: Infinity,
  minY: -Infinity,
  maxY: Infinity,
};

/** Quãng được phép kéo để mỗi khối vẫn còn thấy một phần trong khối cha của nó. */
export function dragLimits(units: readonly Unit[]): DragLimits {
  const limits = { ...NO_LIMITS };
  for (const { bounds: box, parent: holder, isLoose } of units) {
    const parent = isLoose ? holder?.parent : holder;
    if (!parent) continue;
    const area = parent.bounds;
    const keepX = Math.min(KEEP_VISIBLE, box.right - box.left, area.right - area.left);
    const keepY = Math.min(KEEP_VISIBLE, box.bottom - box.top, area.bottom - area.top);
    limits.minX = Math.max(limits.minX, area.left + keepX - box.right);
    limits.maxX = Math.min(limits.maxX, area.right - keepX - box.left);
    limits.minY = Math.max(limits.minY, area.top + keepY - box.bottom);
    limits.maxY = Math.min(limits.maxY, area.bottom - keepY - box.top);
  }
  // Nhiều khối ở các khối cha khác nhau không có quãng chung: để kéo tự do.
  const isPossible = limits.minX <= limits.maxX && limits.minY <= limits.maxY;
  return isPossible ? limits : NO_LIMITS;
}

/** Vùng nhìn thấy của một khối: hộp của từng khối cha, kèm một id để biết khối cha có đang bị kéo. */
export interface ClipArea {
  anchorId: string;
  bounds: Bounds;
}

/** Vùng cắt của từng khối (theo id); khối không nằm trong khối nào thì không có. Dây nối không bị cắt. */
export function clipAreas(hierarchy: Hierarchy): Map<string, ClipArea[]> {
  const result = new Map<string, ClipArea[]>();
  for (const unit of hierarchy.values()) {
    if (!unit.parent || unit.isConnector) continue;
    const areas: ClipArea[] = [];
    for (let at = unit.isLoose ? unit.parent.parent : unit.parent; at; at = at.parent) {
      areas.push({ anchorId: at.nodes[0].id, bounds: at.bounds });
    }
    if (areas.length === 0) continue;
    for (const node of unit.nodes) result.set(node.id, areas);
  }
  return result;
}

/** Phần giao của các vùng cắt, tính cả quãng đang kéo; null nếu không còn phần nào thấy được. */
export function visibleArea(
  areas: readonly ClipArea[],
  shift: { ids: ReadonlySet<string>; dx: number; dy: number } | null
): Bounds | null {
  let area: Bounds = { left: -Infinity, top: -Infinity, right: Infinity, bottom: Infinity };
  for (const { anchorId, bounds } of areas) {
    const isMoving = shift?.ids.has(anchorId);
    const dx = isMoving ? (shift?.dx ?? 0) : 0;
    const dy = isMoving ? (shift?.dy ?? 0) : 0;
    area = {
      left: Math.max(area.left, bounds.left + dx),
      top: Math.max(area.top, bounds.top + dy),
      right: Math.min(area.right, bounds.right + dx),
      bottom: Math.min(area.bottom, bounds.bottom + dy),
    };
  }
  return area.left < area.right && area.top < area.bottom ? area : null;
}
