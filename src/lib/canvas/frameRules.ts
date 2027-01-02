import type { ShapeNode, ShapeTransform } from "@fsd/contract";
import { nodeBounds, type Bounds } from "./frame";
import { groupOf, isActor } from "./membership";

/*
 * Quy tắc: hai Frame không đè lên nhau và không lồng vào nhau. Chạm mép thì được.
 * Khung hệ thống (frame nằm trong một component) không theo quy tắc này.
 */

/** Khoảng hở chừa lại khi phải đẩy frame ra chỗ trống. */
const FRAME_GAP = 24;

export const FRAME_OVERLAP_MESSAGE = "Các frame không được chồng lên nhau.";

export const isExclusiveFrame = (node: ShapeNode) =>
  node.kind === "frame" && groupOf(node) === null;

const overlaps = (a: Bounds, b: Bounds) =>
  a.left < b.right && b.left < a.right && a.top < b.bottom && b.top < a.bottom;

/**
 * Quãng dời ngắn nhất để các frame trong `moving` (giữ nguyên vị trí tương đối) không đè frame nào
 * trong `fixed`. Đang không đè thì đứng yên.
 */
export function freeShift(moving: readonly Bounds[], fixed: readonly Bounds[]) {
  const isClear = (dx: number, dy: number) =>
    moving.every((box) => {
      const moved = {
        left: box.left + dx,
        right: box.right + dx,
        top: box.top + dy,
        bottom: box.bottom + dy,
      };
      return fixed.every((other) => !overlaps(moved, other));
    });
  if (isClear(0, 0)) return { dx: 0, dy: 0 };
  // Chỗ trống gần nhất luôn kề mép một frame nào đó, nên chỉ cần thử các quãng dời tới mép.
  const xs = new Set([0]);
  const ys = new Set([0]);
  for (const box of moving) {
    for (const other of fixed) {
      xs.add(other.right + FRAME_GAP - box.left).add(other.left - FRAME_GAP - box.right);
      ys.add(other.bottom + FRAME_GAP - box.top).add(other.top - FRAME_GAP - box.bottom);
    }
  }
  const candidates = [...xs].flatMap((dx) => [...ys].map((dy) => ({ dx, dy })));
  candidates.sort((a, b) => Math.hypot(a.dx, a.dy) - Math.hypot(b.dx, b.dy));
  return candidates.find(({ dx, dy }) => isClear(dx, dy)) ?? { dx: 0, dy: 0 };
}

/** Quãng dời cho một cụm khối sắp được thêm vào board, để frame trong đó rơi vào chỗ trống. */
export function newFramesShift(created: readonly ShapeNode[], existing: Iterable<ShapeNode>) {
  const boundsOfFrames = (nodes: readonly ShapeNode[]) =>
    nodes.filter(isExclusiveFrame).map(nodeBounds);
  return freeShift(boundsOfFrames(created), boundsOfFrames([...existing]));
}

/** Đổi vị trí/kích thước theo `transforms` có làm hai frame vốn tách nhau đè lên nhau không. */
export function addsFrameOverlap(
  nodes: ReadonlyMap<string, ShapeNode>,
  transforms: readonly ShapeTransform[]
): boolean {
  const next = new Map(transforms.map((item) => [item.id, item]));
  const frames = [...nodes.values()].filter(isExclusiveFrame);
  const after = (node: ShapeNode) => nodeBounds({ ...node, ...next.get(node.id) });
  return frames.some(
    (frame) =>
      next.has(frame.id) &&
      frames.some(
        (other) =>
          other !== frame &&
          overlaps(after(frame), after(other)) &&
          !overlaps(nodeBounds(frame), nodeBounds(other))
      )
  );
}

/** Chừa 1px để làm tròn số khi lưu không biến "chạm mép" thành "đè lên". */
const RESIZE_GAP = 1;

/**
 * Khung đang kéo đổi cỡ từ `from` tới `to`: dừng cạnh đang kéo ở mép frame khác thay vì đè lên.
 * Frame chéo góc thì chỉ cần chặn một chiều, chọn chiều còn giữ được diện tích lớn hơn.
 */
export function clampResize(from: Bounds, to: Bounds, fixed: readonly Bounds[]): Bounds {
  const area = (box: Bounds) =>
    Math.max(0, box.right - box.left) * Math.max(0, box.bottom - box.top);
  return fixed.reduce((box, other) => {
    if (!overlaps(box, other)) return box;
    const stops: Bounds[] = [];
    if (from.right <= other.left) stops.push({ ...box, right: other.left - RESIZE_GAP });
    if (from.left >= other.right) stops.push({ ...box, left: other.right + RESIZE_GAP });
    if (from.bottom <= other.top) stops.push({ ...box, bottom: other.top - RESIZE_GAP });
    if (from.top >= other.bottom) stops.push({ ...box, top: other.bottom + RESIZE_GAP });
    // Vốn đã đè nhau (board cũ) thì không chặn.
    return stops.sort((a, b) => area(b) - area(a))[0] ?? box;
  }, to);
}

/**
 * Chỗ trống gần `spot` nhất cho một tác nhân: ngoài mọi khung hệ thống và không đè tác nhân khác.
 * `extent` là bốn mép của khối tính từ gốc đặt (chữ dưới tác nhân thò ra trái gốc).
 */
export function actorSpot(
  spot: { x: number; y: number },
  extent: Bounds,
  nodes: readonly ShapeNode[]
) {
  const taken = nodes
    .filter((node) => isActor(node) || (node.kind === "frame" && !isExclusiveFrame(node)))
    .map(nodeBounds);
  const box = {
    left: spot.x + extent.left,
    top: spot.y + extent.top,
    right: spot.x + extent.right,
    bottom: spot.y + extent.bottom,
  };
  const { dx, dy } = freeShift([box], taken);
  return { x: spot.x + dx, y: spot.y + dy };
}
