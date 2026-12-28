import test from "node:test";
import assert from "node:assert/strict";
import type { ShapeNode } from "@fsd/contract";
import { createNode } from "../src/lib/canvas/defaults";
import {
  clampResize,
  addsFrameOverlap,
  freeShift,
  newFramesShift,
} from "../src/lib/canvas/frameRules";

const frame = (id: string, x: number, y: number, size = 100): ShapeNode => ({
  ...createNode("frame", { x, y }, []),
  id,
  x,
  y,
  width: size,
  height: size,
  groupId: null,
});

test("frame mới rơi trúng frame khác được đẩy ra chỗ trống gần nhất, chạm mép thì để yên", () => {
  const page = frame("a", 0, 0);
  assert.deepEqual(newFramesShift([frame("n", 100, 0)], [page]), { dx: 0, dy: 0 });
  assert.deepEqual(newFramesShift([frame("n", 80, 10)], [page]), { dx: 44, dy: 0 });
  // Chỗ bên phải đã có frame thì tìm hướng khác.
  const box = { left: 80, top: 10, right: 180, bottom: 110 };
  const fixed = [
    { left: 0, top: 0, right: 100, bottom: 100 },
    { left: 124, top: 0, right: 400, bottom: 100 },
  ];
  const { dx, dy } = freeShift([box], fixed);
  for (const other of fixed) {
    assert.ok(
      box.left + dx >= other.right ||
        box.right + dx <= other.left ||
        box.top + dy >= other.bottom ||
        box.bottom + dy <= other.top
    );
  }
});

test("đổi cỡ làm frame đè nhau bị nhận ra", () => {
  const nodes = new Map([frame("a", 0, 0), frame("b", 150, 0)].map((node) => [node.id, node]));
  const resize = (width: number) => [{ id: "a", x: 0, y: 0, width, height: 100, rotation: 0 }];
  assert.equal(addsFrameOverlap(nodes, resize(150)), false);
  assert.equal(addsFrameOverlap(nodes, resize(151)), true);
});

test("đổi cỡ frame thì dừng ở mép frame bên cạnh", () => {
  const box = (left: number, top: number, right: number, bottom: number) => ({
    left,
    top,
    right,
    bottom,
  });
  const from = box(0, 0, 100, 100);
  const neighbour = box(150, 0, 250, 100);
  assert.deepEqual(clampResize(from, box(0, 0, 200, 120), [neighbour]), box(0, 0, 149, 120));
  assert.deepEqual(clampResize(from, box(0, 0, 120, 100), [neighbour]), box(0, 0, 120, 100));
});
