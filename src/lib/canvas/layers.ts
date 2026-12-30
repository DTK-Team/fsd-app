import type { ShapeNode } from "@fsd/contract";
import { ICON_FONT_FAMILY } from "./blocks/icons";
import type { BlockPreset } from "./blocks/parts";
import { isConnector, readConnector } from "./connector";
import { buildHierarchy, type Unit } from "./hierarchy";
import { nodeBounds } from "./frame";
import { freedomOf } from "./membership";
import { canEditText } from "./textEdit";
import { ELLIPSE_RADIUS } from "./tokens";

export type LayerIcon =
  "frame" | "group" | "text" | "image" | "ellipse" | "connector" | "icon" | "shape";

/** Một dòng trong bảng Layers: một khối, hoặc một component ghép (nhiều khối chung groupId). */
export interface LayerItem {
  id: string;
  label: string;
  icon: LayerIcon;
  nodeIds: string[];
  /** Chính các khối của dòng này, dùng để vẽ hình xem trước. */
  nodes: ShapeNode[];
  locked: boolean;
  visible: boolean;
  /** Một phần của component ghép: `locked` cho biết phần đó đang khóa liền với component. */
  isPart: boolean;
  /** Kéo được khối khác vào trong. */
  canHold: boolean;
  isFrame: boolean;
  children: LayerItem[];
}

const MIN_BOX = 8;
const NAME_SEPARATOR = " · "; // tên các phần của component: "Thẻ · Tiêu đề"

function iconOf(node: ShapeNode): LayerIcon {
  if (isConnector(node)) return "connector";
  if (node.kind === "frame" || node.kind === "image") return node.kind;
  if (node.style.fontFamily === ICON_FONT_FAMILY) return "icon";
  if (node.kind === "text") return "text";
  return node.style.borderRadius >= ELLIPSE_RADIUS ? "ellipse" : "shape";
}

function labelOf(node: ShapeNode, prefix = ""): string {
  const content = node.kind === "text" && canEditText(node) ? node.text?.trim().split("\n")[0] : "";
  const label = content || node.name.slice(prefix.length) || node.kind;
  return label[0].toUpperCase() + label.slice(1);
}

const toItem = (node: ShapeNode, prefix = ""): LayerItem => {
  const hasPrefix = prefix !== "" && node.name.startsWith(prefix);
  return {
    id: node.id,
    label: labelOf(node, hasPrefix ? prefix : ""),
    icon: iconOf(node),
    nodeIds: [node.id],
    nodes: [node],
    locked: node.locked,
    visible: node.visible,
    isPart: false,
    canHold: false,
    isFrame: false,
    children: [],
  };
};

/** Tên component, suy từ phần đầu tên mà nhiều khối cùng có (dữ liệu không lưu tên nhóm). */
function componentName(parts: readonly ShapeNode[]): string | null {
  const counts = new Map<string, number>();
  for (const { name } of parts) {
    const [first, ...rest] = name.split(NAME_SEPARATOR);
    if (rest.length > 0) counts.set(first, (counts.get(first) ?? 0) + 1);
  }
  const [best] = [...counts].sort((a, b) => b[1] - a[1]);
  return best && best[1] > 1 ? best[0] : null;
}

function groupItem(groupId: string, parts: ShapeNode[]): LayerItem {
  const component = componentName(parts);
  const prefix = component ? `${component}${NAME_SEPARATOR}` : "";
  return {
    id: groupId,
    label: component ?? "Nhóm",
    icon: "group",
    nodeIds: parts.map((part) => part.id),
    nodes: parts,
    locked: parts.every((part) => part.locked),
    visible: parts.some((part) => part.visible),
    isPart: false,
    canHold: true,
    isFrame: false,
    children: parts.map((part) => ({
      ...toItem(part, prefix),
      isPart: true,
      locked: part.locked || !freedomOf(part),
    })),
  };
}

/** Khối đơn chứa được khối khác: frame, hoặc hình chữ nhật (không phải đường kẻ, hình elip). */
const isBox = ({ nodes: [node] }: Unit) =>
  node.kind === "rect" && iconOf(node) === "shape" && node.width > MIN_BOX && node.height > MIN_BOX;

/** Cây lớp, lớp trên cùng đứng đầu. */
export function buildLayerTree(nodes: Iterable<ShapeNode>): LayerItem[] {
  const topZ = (unit: Unit) => unit.nodes[0].zIndex;
  const toLayer = (unit: Unit): LayerItem => {
    const apart = unit.children.filter((child) => child.partOf);
    const nodesOfUnit = [...unit.nodes, ...apart.flatMap((child) => child.nodes)].sort(
      (a, b) => b.zIndex - a.zIndex
    );
    const isGroup = nodesOfUnit.length > 1;
    const item = isGroup ? groupItem(unit.ref, nodesOfUnit) : toItem(nodesOfUnit[0]);
    // Component: các phần của nó và những khối nằm trong nó xếp chung theo lớp.
    const parts = item.children.map((child, i) => ({ z: nodesOfUnit[i].zIndex, item: child }));
    const inner = unit.children
      .filter((child) => !child.partOf)
      .map((child) => ({ z: topZ(child), item: toLayer(child) }));
    return {
      ...item,
      canHold: isGroup || unit.isFrame || isBox(unit),
      isFrame: unit.isFrame,
      children: [...parts, ...inner].sort((a, b) => b.z - a.z).map((entry) => entry.item),
    };
  };
  return [...buildHierarchy(nodes).values()]
    .filter((unit) => !unit.parent)
    .sort((a, b) => topZ(b) - topZ(a))
    .map(toLayer);
}

/** Mọi khối thuộc dòng này, kể cả khối nằm trong nó. */
export function layerNodeIds(item: LayerItem): string[] {
  return [...new Set([...item.nodeIds, ...item.children.flatMap(layerNodeIds)])];
}

/** Dựng mẫu xem trước từ đúng các khối của dòng (kể cả khối nằm trong). */
export function layerPreview(item: LayerItem): BlockPreset {
  const byNodeId = new Map<string, ShapeNode>();
  const collect = ({ nodes, children }: LayerItem) => {
    for (const node of nodes) byNodeId.set(node.id, node);
    children.forEach(collect);
  };
  collect(item);
  const nodes = [...byNodeId.values()].sort((a, b) => a.zIndex - b.zIndex);
  const boxes = nodes.map(nodeBounds);
  const left = Math.min(...boxes.map((box) => box.left));
  const top = Math.min(...boxes.map((box) => box.top));
  return {
    id: item.id,
    label: item.label,
    keywords: "",
    // `text` của frame là kiểu thiết bị, không phải chữ để in lên hình thu nhỏ.
    parts: nodes.map((node) => {
      const { kind, x, y, width, height, rotation, style, text } = node;
      const part = { kind, x: x - left, y: y - top, width, height, rotation, style };
      // Dây nối giữ kiểu đường và ký hiệu hai đầu; khối được nối không cần cho hình thu nhỏ.
      return isConnector(node)
        ? { ...part, connector: readConnector(node) }
        : { ...part, text: kind === "frame" ? "" : (text ?? "") };
    }),
  };
}

export interface LayerRow {
  item: LayerItem;
  depth: number;
  selected: boolean;
  /** Nằm trong một dòng đang chọn: tô nhạt cùng khối với dòng đó. */
  inSelected: boolean;
}

/** Các dòng đang hiện, theo những dòng đã mở. */
export function visibleLayerRows(
  tree: readonly LayerItem[],
  expanded: ReadonlySet<string>,
  selectedIds: ReadonlySet<string>
): LayerRow[] {
  const rows: LayerRow[] = [];
  const walk = (items: readonly LayerItem[], depth: number, inSelected: boolean) => {
    for (const item of items) {
      const selected = !inSelected && item.nodeIds.every((id) => selectedIds.has(id));
      rows.push({ item, depth, selected, inSelected });
      if (expanded.has(item.id)) walk(item.children, depth + 1, inSelected || selected);
    }
  };
  walk(tree, 0, false);
  return rows;
}

/** Id các dòng cha cần mở để thấy những khối đang chọn. */
export function ancestorsOfSelection(
  tree: readonly LayerItem[],
  selectedIds: ReadonlySet<string>
): string[] {
  const result: string[] = [];
  const walk = (item: LayerItem): boolean => {
    if (item.nodeIds.every((id) => selectedIds.has(id))) return true;
    const found = item.children.filter(walk).length > 0;
    if (found) result.push(item.id);
    return found;
  };
  tree.forEach(walk);
  return result;
}
