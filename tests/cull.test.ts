import { routeBounds } from "../src/lib/canvas/connector";
import test from "node:test";
import assert from "node:assert/strict";
import type { ShapeNode } from "@fsd/contract";
import { MockAdapter } from "../src/adapters/mockAdapter";
import { createSheetView, MAIN_SHEET_ID } from "../src/lib/canvas/sheets";
import { filterVisibleNodes, isTooSmall, nodesInBox, sameShapeNode } from "../src/lib/canvas/cull";
import { nodeBounds } from "../src/lib/canvas/frame";
import { createNode } from "../src/lib/canvas/defaults";

// Chạy: npx esbuild tests/cull.test.ts --bundle --platform=node --format=esm | node --input-type=module
function makeNode(id: string, x: number, y: number, zIndex: number): ShapeNode {
  return {
    id,
    kind: "rect",
    x,
    y,
    width: 100,
    height: 60,
    rotation: 0,
    zIndex,
    locked: false,
    visible: true,
    name: `Node ${id}`,
    style: {
      fill: "#ffffff",
      stroke: "#111827",
      strokeWidth: 2,
      opacity: 1,
    },
  };
}

test("sameShapeNode compares structurally without JSON.stringify", () => {
  const a = makeNode("n1", 10, 20, 1);
  const b: ShapeNode = { ...a, style: { ...a.style } };
  assert.equal(sameShapeNode(a, a), true);
  assert.equal(sameShapeNode(a, b), true);
  assert.equal(sameShapeNode(a, { ...b, x: 11 }), false);
  assert.equal(sameShapeNode(a, { ...b, text: "hello" }), false);
  assert.equal(sameShapeNode(a, { ...b, style: { ...b.style, fill: "#000000" } }), false);
  assert.equal(sameShapeNode(a, { ...b, style: { ...b.style, radius: 8 } }), false);
});

test("filterVisibleNodes culls off-screen nodes on small boards too", () => {
  const sorted = [makeNode("near", 100, 100, 0), makeNode("far", 50_000, 50_000, 1)];
  const result = filterVisibleNodes({
    sorted,
    viewportWidth: 1200,
    viewportHeight: 800,
    scale: 1,
    offsetX: 0,
    offsetY: 0,
  });
  assert.deepEqual(
    result.map((node) => node.id),
    ["near"]
  );
});

test("filterVisibleNodes culls far nodes while keeping visible, edge, alwaysInclude, ancestor frames, and spanning connectors", () => {
  const sorted: ShapeNode[] = [];
  for (let i = 0; i < 100; i += 1) {
    sorted.push(makeNode(`far-${i}`, 10_000 + i * 200, 10_000, i));
  }
  const visibleNode = makeNode("vis", 200, 200, 500);
  const edgeNode = makeNode("edge", 1190, 200, 501);
  const selectedFarNode = makeNode("selected-far", -8000, -8000, 502);
  const offscreenParent = makeNode("frame-parent", -5000, -5000, 503);
  const spanningConnector = makeNode("conn", -3000, -3000, 504);

  sorted.push(visibleNode, edgeNode, selectedFarNode, offscreenParent, spanningConnector);

  const result = filterVisibleNodes({
    sorted,
    viewportWidth: 1200,
    viewportHeight: 800,
    scale: 1,
    offsetX: 0,
    offsetY: 0,
    alwaysIncludeIds: new Set(["selected-far"]),
    parentOf: new Map([["vis", "frame-parent"]]),
    connectorBounds: new Map([["conn", { left: -3000, top: 100, right: 500, bottom: 300 }]]),
  });

  assert.deepEqual(
    result.map((n) => n.id),
    ["vis", "edge", "selected-far", "frame-parent", "conn"]
  );
});

test("MockAdapter and sheetView dispatchCommandDelta return minimal delta", async () => {
  const adapter = new MockAdapter();
  const [{ id }] = await adapter.listBoards();
  const sheet = createSheetView(adapter, MAIN_SHEET_ID);
  assert.ok(sheet.dispatchCommandDelta, "sheetView should expose dispatchCommandDelta");

  const node = makeNode("delta-node-1", 40, 50, 99);
  const created = await sheet.dispatchCommandDelta(id, { type: "CreateShape", node });
  assert.deepEqual(
    created.added.map((n) => n.id),
    ["delta-node-1"]
  );
  assert.equal(created.updated.length, 0);

  const moved = await sheet.dispatchCommandDelta(id, {
    type: "CommitTransform",
    transforms: [{ id: "delta-node-1", x: 140, y: 250, width: 100, height: 60, rotation: 0 }],
  });
  assert.equal(moved.added.length, 0);
  assert.deepEqual(
    moved.updated.map((n) => [n.id, n.x, n.y]),
    [["delta-node-1", 140, 250]]
  );

  const deleted = await sheet.dispatchCommandDelta(id, {
    type: "DeleteShapes",
    ids: ["delta-node-1"],
  });
  assert.deepEqual(deleted.removedIds, ["delta-node-1"]);
});

test("routeBounds covers the bend points of a routed connector", () => {
  const bounds = routeBounds(
    { x: 0, y: 0, length: 100, rotation: 0, via: [{ x: 50, y: 900 }] },
    "poly"
  );
  assert.ok(bounds.bottom >= 900);
});

test("filterVisibleNodes draws only the children of a frame that touch the camera", () => {
  const frame = makeNode("frame", 0, 0, 0);
  frame.width = 5000;
  frame.height = 5000;
  const inside = makeNode("inside", 100, 100, 1);
  const outside = makeNode("outside", 3000, 100, 2);
  const result = filterVisibleNodes({
    sorted: [frame, inside, outside],
    viewportWidth: 1200,
    viewportHeight: 800,
    scale: 1,
    offsetX: 0,
    offsetY: 0,
    parentOf: new Map([
      ["inside", "frame"],
      ["outside", "frame"],
    ]),
  });
  assert.deepEqual(
    result.map((node) => node.id),
    ["frame", "inside"]
  );
});

test("filterVisibleNodes hides blocks too small to see but keeps frames and the selection", () => {
  const frame = makeNode("frame", 0, 0, 0);
  frame.kind = "frame";
  const block = makeNode("block", 10, 10, 1);
  const picked = makeNode("picked", 300, 10, 2);
  const view = {
    sorted: [frame, block, picked],
    viewportWidth: 1200,
    viewportHeight: 800,
    scale: 0.01,
    offsetX: 0,
    offsetY: 0,
  };
  const ids = (nodes: ShapeNode[]) => nodes.map((node) => node.id);
  assert.deepEqual(ids(filterVisibleNodes(view)), ["frame"]);
  assert.deepEqual(ids(filterVisibleNodes({ ...view, selectedIds: new Set(["picked"]) })), [
    "frame",
    "picked",
  ]);
});

test("filterVisibleNodes hides text too tiny to read even when its box is wide", () => {
  const caption = makeNode("caption", 0, 0, 0);
  caption.kind = "text";
  caption.width = 248;
  caption.style = { ...caption.style, fontSize: 14 };
  const view = {
    sorted: [caption],
    viewportWidth: 1200,
    viewportHeight: 800,
    offsetX: 0,
    offsetY: 0,
  };
  assert.equal(filterVisibleNodes({ ...view, scale: 1 }).length, 1);
  assert.equal(filterVisibleNodes({ ...view, scale: 0.1 }).length, 0);
});

test("filterVisibleNodes measures blocks by area but lines by length", () => {
  const strip = makeNode("strip", 0, 0, 0);
  strip.width = 100;
  strip.height = 20;
  const line = makeNode("line", 0, 50, 1);
  line.width = 320;
  line.height = 1;
  const result = filterVisibleNodes({
    sorted: [strip, line],
    viewportWidth: 1200,
    viewportHeight: 800,
    scale: 0.1,
    offsetX: 0,
    offsetY: 0,
  });
  assert.deepEqual(
    result.map((node) => node.id),
    ["line"]
  );
});

test("marquee reaches blocks too small to be drawn at low zoom", () => {
  const label = { ...createNode("text", { x: 20, y: 20 }, []), id: "label" };
  const hidden = { ...createNode("rect", { x: 30, y: 30 }, []), id: "hidden", visible: false };
  const far = { ...createNode("rect", { x: 900, y: 900 }, []), id: "far" };
  assert.equal(isTooSmall(label, nodeBounds(label), 0.15), true);
  assert.deepEqual(nodesInBox([label, hidden, far], { left: 0, top: 0, right: 200, bottom: 200 }), [
    "label",
  ]);
});
