import test from "node:test";
import assert from "node:assert/strict";
import { SHAPE_KINDS } from "@drawteam/contract";
import { isConnector, readConnector } from "../src/lib/canvas/connector";
import {
  buildDrawnNode,
  constrainEnd,
  drawnBox,
  isDrawTool,
  toolForKey,
  TOOLS,
} from "../src/lib/canvas/tools";

// Chạy: npx esbuild tests/tools.test.ts --bundle --platform=node --format=esm | node --input-type=module
const at = (x: number, y: number) => ({ x, y });

// Happy path
test("every drawing tool builds one node of a v1 kind", () => {
  for (const { id } of TOOLS) {
    if (!isDrawTool(id)) continue;
    const node = buildDrawnNode(id, at(10, 20), at(210, 120), []);
    assert.ok(node && (SHAPE_KINDS as readonly string[]).includes(node.kind), id);
    assert.equal(node.groupId, null, id);
  }
});

test("line and arrow become wires with the drawn direction", () => {
  const arrow = buildDrawnNode("arrow", at(0, 0), at(0, 50), [])!;
  assert.ok(isConnector(arrow));
  assert.equal(readConnector(arrow).to.cap, "arrow");
  assert.deepEqual([arrow.width, Math.round(arrow.rotation)], [50, 90]);
  const line = buildDrawnNode("line", at(0, 0), at(50, 0), [])!;
  assert.equal(readConnector(line).to.cap, "none");
});

test("shift draws squares and 45 degree lines", () => {
  assert.deepEqual(constrainEnd("rect", at(0, 0), at(-30, 80)), at(-80, 80));
  const end = constrainEnd("line", at(0, 0), at(100, 8));
  assert.ok(Math.abs(end.y) < 1e-9 && end.x > 100);
});

// Biên
test("dragging up-left gives the same box, never below 8 px", () => {
  assert.deepEqual(drawnBox(at(100, 80), at(0, 0)), { x: 0, y: 0, width: 100, height: 80 });
  assert.deepEqual(drawnBox(at(0, 0), at(7, 8)), { x: 0, y: 0, width: 8, height: 8 });
});

test("a plain click uses the default size and text keeps one full line", () => {
  assert.equal(buildDrawnNode("rect", at(5, 5), null, [])?.width, 160);
  const text = buildDrawnNode("text", at(0, 0), at(300, 5), [])!;
  assert.deepEqual([text.width, text.height], [300, 32]);
});

// Negative
test("unknown keys and non-drawing tools do nothing", () => {
  assert.equal(toolForKey("KeyT"), "text");
  assert.equal(toolForKey("KeyZ"), null);
  assert.equal(toolForKey("Digit1"), null);
  assert.equal(isDrawTool("select") || isDrawTool("hand"), false);
});
