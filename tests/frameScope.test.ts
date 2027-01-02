import test from "node:test";
import assert from "node:assert/strict";
import type { ShapeNode } from "@fsd/contract";
import { frameHolding, frameOfNodes } from "../src/lib/canvas/frameScope";

const node = (id: string, kind: ShapeNode["kind"], x: number, size: number) =>
  ({ id, kind, x, y: x, width: size, height: size, rotation: 0, groupId: null }) as ShapeNode;

test("khối trong frame thuộc frame đó, khối ở ngoài thì không", () => {
  const frameOf = frameOfNodes([
    node("frame", "frame", 0, 100),
    node("inside", "rect", 10, 20),
    node("outside", "rect", 200, 20),
  ]);
  assert.equal(frameOf.get("inside"), "frame");
  assert.equal(frameOf.has("outside"), false);
  assert.equal(frameOf.has("frame"), false);

  assert.equal(frameHolding(["inside"], frameOf), "frame");
  assert.equal(frameHolding(["inside", "frame"], frameOf), null);
  assert.equal(frameHolding([], frameOf), null);
});
