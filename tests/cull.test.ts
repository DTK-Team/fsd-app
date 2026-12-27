import test from "node:test";
import assert from "node:assert/strict";
import type { ShapeNode } from "@fsd/contract";
import { MockAdapter } from "../src/adapters/mockAdapter";
import { createSheetView, MAIN_SHEET_ID } from "../src/lib/canvas/sheets";
import {
  filterVisibleNodes,
  sameShapeNode,
  VIEWPORT_CULL_MARGIN_PX,
  VIEWPORT_CULL_THRESHOLD,
} from "../src/lib/canvas/cull";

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

test("filterVisibleNodes bypasses culling below VIEWPORT_CULL_THRESHOLD", () => {
  const sorted = Array.from({ length: VIEWPORT_CULL_THRESHOLD - 1 }, (_, i) =>
    makeNode(`n${i}`, 50_000 + i * 200, 50_000, i)
  );
  const result = filterVisibleNodes({
    sorted,
    viewportWidth: 1200,
    viewportHeight: 800,
    scale: 1,
    offsetX: 0,
    offsetY: 0,
  });
  assert.equal(result, sorted);
});

test("filterVisibleNodes culls far nodes while keeping visible, margin, alwaysInclude, ancestor frames, and spanning connectors", () => {
  const sorted: ShapeNode[] = [];
  for (let i = 0; i < VIEWPORT_CULL_THRESHOLD + 20; i += 1) {
    sorted.push(makeNode(`far-${i}`, 10_000 + i * 200, 10_000, i));
  }
  const visibleNode = makeNode("vis", 200, 200, 500);
  const marginNode = makeNode("margin", 1200 + VIEWPORT_CULL_MARGIN_PX - 10, 200, 501);
  const selectedFarNode = makeNode("selected-far", -8000, -8000, 502);
  const offscreenParent = makeNode("frame-parent", -5000, -5000, 503);
  const spanningConnector = makeNode("conn", -3000, -3000, 504);

  sorted.push(visibleNode, marginNode, selectedFarNode, offscreenParent, spanningConnector);

  const result = filterVisibleNodes({
    sorted,
    viewportWidth: 1200,
    viewportHeight: 800,
    scale: 1,
    offsetX: 0,
    offsetY: 0,
    alwaysIncludeIds: new Set(["selected-far"]),
    parentOf: new Map([["vis", "frame-parent"]]),
    connectorBounds: new Map([
      ["conn", { left: -3000, top: 100, right: 500, bottom: 300 }],
    ]),
  });

  assert.deepEqual(
    result.map((n) => n.id),
    ["vis", "margin", "selected-far", "frame-parent", "conn"]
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
