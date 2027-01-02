import type { ShapeNode } from "@fsd/contract";
import {
  indexByRef,
  isConnector,
  refOf,
  resolveGeometry,
  writeConnector,
  type ConnectorEnd,
} from "../connector";
import { createNode, shapeName } from "../defaults";
import { isEntity, readEntity } from "../entity";
import { makeId } from "../id";
import { ACTOR_PREFIX } from "../membership";
import { ICON_FONT_FAMILY } from "./icons";
import type { BlockPart, BlockPreset, ConnectorPart } from "./parts";

function partName(block: BlockPreset, part: BlockPart): string {
  const isIcon = part.style?.fontFamily === ICON_FONT_FAMILY;
  const detail = isIcon ? "icon" : part.text?.split("\n")[0].trim() || part.kind;
  return `${block.label} · ${detail}`;
}

/** Bốn mép của element tính từ gốc đặt khối, có tính các phần đã xoay. Mép trái, trên có thể âm. */
export function blockExtent(block: BlockPreset) {
  const corners = block.parts.flatMap((part) => {
    const angle = ((part.rotation ?? 0) * Math.PI) / 180;
    return [
      [0, 0],
      [part.width, 0],
      [0, part.height],
      [part.width, part.height],
    ].map(([x, y]) => ({
      x: part.x + x * Math.cos(angle) - y * Math.sin(angle),
      y: part.y + x * Math.sin(angle) + y * Math.cos(angle),
    }));
  });
  return {
    left: Math.min(...corners.map((corner) => corner.x)),
    top: Math.min(...corners.map((corner) => corner.y)),
    right: Math.max(...corners.map((corner) => corner.x)),
    bottom: Math.max(...corners.map((corner) => corner.y)),
  };
}

/** Kích thước element tính từ gốc đặt khối. */
export function blockSize(block: BlockPreset) {
  const { right, bottom } = blockExtent(block);
  return { width: right, height: bottom };
}

/** Góc trên-trái để tâm của element nằm đúng tại `center`. */
export function centeredOrigin(block: BlockPreset, center: { x: number; y: number }) {
  const { width, height } = blockSize(block);
  return { x: center.x - width / 2, y: center.y - height / 2 };
}

/** Dựng các ShapeNode của element; các phần dính liền dùng chung một groupId. */
export function buildBlockNodes(
  block: BlockPreset,
  origin: { x: number; y: number },
  existing: Iterable<ShapeNode>
): ShapeNode[] {
  const others = [...existing];
  const x = Math.round(origin.x);
  const y = Math.round(origin.y);
  const units = new Map<string, { size: number; groupId: string }>();
  for (const { unit = "", connector, actor } of block.parts) {
    if (connector) continue; // dây nối luôn là khối riêng
    const known = units.get(unit);
    const groupId = known?.groupId ?? (actor ? ACTOR_PREFIX : "") + makeId();
    units.set(unit, { size: (known?.size ?? 0) + 1, groupId });
  }
  const nodes = block.parts.map((part, index): ShapeNode => {
    const owner = part.connector ? undefined : units.get(part.unit ?? "");
    const base = createNode(part.kind, { x, y }, others);
    return {
      ...base,
      x: x + part.x,
      y: y + part.y,
      width: part.width,
      height: part.height,
      rotation: part.rotation ?? 0,
      zIndex: base.zIndex + index,
      style: { ...base.style, ...part.style },
      groupId: owner && owner.size > 1 ? owner.groupId : null,
      name: part.connector
        ? `Dây nối · ${block.label}`
        : block.parts.length > 1
          ? partName(block, part)
          : base.name,
      text: part.text ?? base.text,
    };
  });
  // Bảng Layers hiện tên thực thể thay cho "Rect 3".
  const renamed = nodes.map((node) =>
    isEntity(node) ? { ...node, name: readEntity(node.text).name || node.name } : node
  );
  const named =
    renamed.length === 1 ? [{ ...renamed[0], name: shapeName(renamed[0], others) }] : renamed;
  return attachConnectors(block, named);
}

/** Điền khối được nối vào các dây của mẫu và đặt dây đúng vị trí ngay khi tạo. */
function attachConnectors(block: BlockPreset, nodes: ShapeNode[]): ShapeNode[] {
  const refByUnit = new Map<string, string>();
  block.parts.forEach((part, i) => {
    if (part.unit && !part.connector) refByUnit.set(part.unit, refOf(nodes[i]));
  });
  const toEnd = ({ unit, cap = "none", label = "" }: ConnectorPart["from"]): ConnectorEnd => ({
    ref: (unit && refByUnit.get(unit)) || null,
    cap,
    label,
  });
  const linked = nodes.map((node, i) => {
    const { connector } = block.parts[i];
    if (!connector) return node;
    const { from, to, ...rest } = connector;
    return { ...node, text: writeConnector({ ...rest, from: toEnd(from), to: toEnd(to) }) };
  });
  const index = indexByRef(linked);
  return linked.map((node) => {
    if (!isConnector(node)) return node;
    const { x, y, length, rotation } = resolveGeometry(node, index);
    return { ...node, x, y, width: length, rotation };
  });
}
