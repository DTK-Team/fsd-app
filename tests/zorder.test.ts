import test from "node:test";
import assert from "node:assert/strict";
import type { ShapeNode } from "@drawteam/contract";
import { computeReorder } from "../src/lib/canvas/zorder";

function makeNode(id: string, zIndex: number): ShapeNode {
  return {
    id,
    kind: "rect",
    x: 0,
    y: 0,
    width: 100,
    height: 60,
    rotation: 0,
    zIndex,
    locked: false,
    visible: true,
    name: id,
    style: {
      fill: "#FFFFFF",
      stroke: "#18181B",
      strokeWidth: 1,
      borderRadius: 0,
      fontSize: 14,
      color: "#09090B",
      opacity: 1,
    },
  };
}

test("computeReorder handles forward and backward on single and multi-select", () => {
  const nodes = [makeNode("A", 0), makeNode("B", 1), makeNode("C", 2), makeNode("D", 3)];

  assert.deepEqual(computeReorder(nodes, ["B"], "forward"), [
    { id: "C", zIndex: 1 },
    { id: "B", zIndex: 2 },
  ]);
  assert.deepEqual(computeReorder(nodes, ["B", "C"], "backward"), [
    { id: "B", zIndex: 0 },
    { id: "C", zIndex: 1 },
    { id: "A", zIndex: 2 },
  ]);
});

test("computeReorder handles front and back while preserving relative order", () => {
  const nodes = [makeNode("A", 0), makeNode("B", 1), makeNode("C", 2), makeNode("D", 3)];

  assert.deepEqual(computeReorder(nodes, ["A", "B"], "front"), [
    { id: "C", zIndex: 0 },
    { id: "D", zIndex: 1 },
    { id: "A", zIndex: 2 },
    { id: "B", zIndex: 3 },
  ]);
  assert.deepEqual(computeReorder(nodes, ["C"], "back"), [
    { id: "C", zIndex: 0 },
    { id: "A", zIndex: 1 },
    { id: "B", zIndex: 2 },
  ]);
});

test("computeReorder returns empty changes when selection is already at boundary", () => {
  const nodes = [makeNode("A", 0), makeNode("B", 1), makeNode("C", 2)];

  assert.deepEqual(computeReorder(nodes, ["C"], "forward"), []);
  assert.deepEqual(computeReorder(nodes, ["C"], "front"), []);
  assert.deepEqual(computeReorder(nodes, ["A"], "backward"), []);
  assert.deepEqual(computeReorder(nodes, ["A"], "back"), []);
});
