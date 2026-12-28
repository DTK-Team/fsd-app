import type { ShapeNode } from "@fsd/contract";
import type { Shift } from "./connector";
import type { Bounds } from "./frame";
import { boundsOf, contains } from "./hierarchy";
import { layerNodeIds, type LayerItem } from "./layers";
import { membershipOf, withParent, type MembershipChange } from "./membership";
import type { ZChange } from "./zorder";

/** `before` là nằm trên trong danh sách, tức là lớp cao hơn. */
export type DropPosition = "before" | "after" | "inside";

export interface LayerMove {
  itemId: string;
  targetId: string;
  position: DropPosition;
}

export interface LayerMovePlan {
  nodeIds: string[];
  /** Dời trên canvas khi khối vào một khối cha mà đang nằm ngoài khối đó. */
  shift: Shift | null;
  /** `groupId` mới của các khối trong dòng khi đổi khối cha. */
  memberships: MembershipChange[];
  zChanges: ZChange[];
}

export const LAYER_MOVE_ERRORS = {
  locked: "Khối đang bị khóa. Mở khóa trước khi di chuyển.",
  lockedFrame: "Frame đang bị khóa, không thể thêm khối vào.",
  lockedPart: "Phần này đang khóa trong component. Mở khóa nó trước khi di chuyển.",
  nestedFrame: "Frame không thể nằm trong frame hay nhóm khác.",
} as const;

interface Located {
  item: LayerItem;
  /** Các dòng chứa nó, gần nhất đứng đầu. */
  parents: LayerItem[];
}

function locate(tree: readonly LayerItem[], id: string, parents: LayerItem[] = []): Located | null {
  for (const item of tree) {
    if (item.id === id) return { item, parents };
    const found = locate(item.children, id, [item, ...parents]);
    if (found) return found;
  }
  return null;
}

const flatten = (items: readonly LayerItem[]): LayerItem[] =>
  items.flatMap((item) => [item, ...flatten(item.children)]);

/** Quãng dời để đoạn [start, end] nằm trong [min, max]; dài hơn thì canh theo mép đầu. */
function fit(start: number, end: number, min: number, max: number): number {
  if (start < min || end - start > max - min) return min - start;
  return end > max ? max - end : 0;
}

/** Chèn `moved` vào vị trí `index` của `rest` (dưới lên trên), chỉ đổi zIndex khi bắt buộc. */
function assignZ(rest: ShapeNode[], moved: ShapeNode[], index: number): ZChange[] {
  const next = [...rest.slice(0, index), ...moved, ...rest.slice(index)];
  const movedIds = new Set(moved.map((node) => node.id));
  let previous = index === 0 && rest.length > 0 ? rest[0].zIndex - moved.length - 1 : -Infinity;
  const changes: ZChange[] = [];
  for (const node of next) {
    const isKept = !movedIds.has(node.id) && node.zIndex > previous;
    const zIndex = isKept ? node.zIndex : previous === -Infinity ? 0 : previous + 1;
    if (zIndex !== node.zIndex) changes.push({ id: node.id, zIndex });
    previous = zIndex;
  }
  return changes;
}

/**
 * Tính các thay đổi khi kéo một dòng Layers tới chỗ khác. Trả chuỗi lỗi nếu không được phép, null nếu
 * không có gì để làm.
 */
export function planLayerMove(
  nodes: readonly ShapeNode[],
  tree: readonly LayerItem[],
  { itemId, targetId, position }: LayerMove
): LayerMovePlan | string | null {
  const source = locate(tree, itemId);
  const target = locate(tree, targetId);
  if (!source || !target) return null;
  const { item } = source;
  if (item === target.item || target.parents.includes(item)) return null;

  const isInside = position === "inside" && target.item.canHold;
  const parent = (isInside ? target.item : target.parents[0]) ?? null;
  const oldParent = source.parents[0] ?? null;
  const isNewParent = parent !== oldParent;
  if (item.locked) return item.isPart ? LAYER_MOVE_ERRORS.lockedPart : LAYER_MOVE_ERRORS.locked;
  if (isNewParent && parent?.locked) {
    return parent.isFrame ? LAYER_MOVE_ERRORS.lockedFrame : LAYER_MOVE_ERRORS.locked;
  }

  const holdsFrame = (layer: LayerItem): boolean =>
    layer.isFrame || layer.children.some(holdsFrame);
  if (isNewParent && parent && !item.isPart && holdsFrame(item)) {
    return LAYER_MOVE_ERRORS.nestedFrame;
  }

  const byId = new Map(nodes.map((node) => [node.id, node]));
  const boundsOfItem = (layer: LayerItem): Bounds =>
    boundsOf(layer.nodeIds.flatMap((id) => byId.get(id) ?? []));
  const movedIds = new Set(layerNodeIds(item));
  const box = boundsOfItem(item);

  // Ngoài khối cha thì bị cắt mất, nên khối vừa vào phải được dời vào vùng nhìn thấy.
  let shift: Shift | null = null;
  if (isNewParent && parent && item.icon !== "connector") {
    const area = boundsOfItem(parent);
    const dx = fit(box.left, box.right, area.left, area.right);
    const dy = fit(box.top, box.bottom, area.top, area.bottom);
    if (dx !== 0 || dy !== 0) shift = { ids: movedIds, dx, dy };
  }

  // ---------- Thứ tự lớp ----------
  const ordered = [...nodes].sort((a, b) => a.zIndex - b.zIndex);
  const rest = ordered.filter((node) => !movedIds.has(node.id));
  const anchorIds = new Set(layerNodeIds(target.item));
  const anchors = rest.flatMap((node, i) => (anchorIds.has(node.id) ? [i] : []));
  const index = position === "after" ? Math.min(...anchors) : Math.max(...anchors) + 1;
  const moved = ordered.filter((node) => movedIds.has(node.id));
  const isSameOrder = [...rest.slice(0, index), ...moved, ...rest.slice(index)].every(
    (node, i) => node === ordered[i]
  );
  const zChanges = isSameOrder ? [] : assignZ(rest, moved, index);

  // Khối ở ngoài cùng nhưng nằm đè lên một Frame: ghi rõ, kẻo đổi lớp xong lại bị tính là con Frame.
  const wouldBeAdopted =
    !isNewParent &&
    !parent &&
    zChanges.length > 0 &&
    flatten(tree).some(
      (layer) => layer.isFrame && layer !== item && contains(boundsOfItem(layer), box)
    );
  const parentRef = parent?.id ?? "";
  const memberships =
    isNewParent || wouldBeAdopted
      ? item.nodeIds.flatMap((id) => {
          const node = byId.get(id);
          if (!node) return [];
          // Phần được tách khỏi component thì thành khối đơn.
          return [
            {
              id,
              groupId: item.isPart ? membershipOf(id, parentRef) : withParent(node, parentRef),
            },
          ];
        })
      : [];
  if (!shift && memberships.length === 0 && zChanges.length === 0) return null;
  return { nodeIds: item.nodeIds, shift, memberships, zChanges };
}
