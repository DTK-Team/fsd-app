import type { ShapeNode } from "@fsd/contract";
import { isEntity, resizeEntity } from "./entity";
import { resizeFontFactor } from "./fontScale";
import { scaleFontSize } from "./measureText";

export interface LiveBox {
  x: number;
  y: number;
  width: number;
  height: number;
  fontSize?: number;
}

/** Cỡ mới của khối có chữ khi đang kéo: cỡ chữ phóng theo nếu kéo cả hai chiều. */
export function resizeWithText(node: ShapeNode, width: number, height: number) {
  if (isEntity(node)) return resizeEntity(node, width, height);
  const factor = resizeFontFactor(width / node.width, height / node.height);
  const fontSize =
    factor === null ? node.style.fontSize : scaleFontSize(node.style.fontSize, factor);
  return { width, height, fontSize };
}
