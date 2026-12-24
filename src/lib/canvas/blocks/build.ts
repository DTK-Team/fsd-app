import type { ShapeNode } from "@drawteam/contract";
import { createNode } from "../defaults";
import { makeId } from "../id";
import { ICON_FONT_FAMILY } from "./icons";
import type { BlockPart, BlockPreset } from "./parts";

function partName(block: BlockPreset, part: BlockPart): string {
  const isIcon = part.style?.fontFamily === ICON_FONT_FAMILY;
  const detail = isIcon ? "icon" : part.text?.split("\n")[0].trim() || part.kind;
  return `${block.label} · ${detail}`;
}

/** Hộp bao của element, có tính các phần đã xoay quanh góc trên-trái của chúng. */
export function blockSize(block: BlockPreset) {
  const corners = block.parts.flatMap((part) => {
    const angle = ((part.rotation ?? 0) * Math.PI) / 180;
    return [
      [part.width, 0],
      [0, part.height],
      [part.width, part.height],
    ].map(([x, y]) => ({
      x: part.x + x * Math.cos(angle) - y * Math.sin(angle),
      y: part.y + x * Math.sin(angle) + y * Math.cos(angle),
    }));
  });
  return {
    width: Math.max(...corners.map((corner) => corner.x)),
    height: Math.max(...corners.map((corner) => corner.y)),
  };
}

/** Dựng các ShapeNode của element; element nhiều phần dùng chung một groupId. */
export function buildBlockNodes(
  block: BlockPreset,
  origin: { x: number; y: number },
  existing: Iterable<ShapeNode>
): ShapeNode[] {
  const others = [...existing];
  const x = Math.round(origin.x);
  const y = Math.round(origin.y);
  const isGroup = block.parts.length > 1;
  const groupId = isGroup ? makeId() : null;
  return block.parts.map((part, index) => {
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
      groupId,
      name: isGroup ? partName(block, part) : base.name,
      text: part.text ?? base.text,
    };
  });
}
