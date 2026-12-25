import test from "node:test";
import assert from "node:assert/strict";
import { isPanKey, panStep } from "../src/lib/canvas/keyPan";
import { TOOLS } from "../src/lib/canvas/tools";

// Chạy: npx esbuild tests/keyPan.test.ts --bundle --platform=node --format=esm | node --input-type=module

// Happy path
test("W A S D move the view up, left, down and right", () => {
  assert.deepEqual(panStep(["KeyW"], 10), { x: 0, y: -9 });
  assert.deepEqual(panStep(["KeyA"], 10), { x: -9, y: 0 });
  assert.deepEqual(panStep(["KeyS"], 10), { x: 0, y: 9 });
  assert.deepEqual(panStep(["KeyD"], 10), { x: 9, y: 0 });
});

test("no tool shortcut uses a movement key, and tool keys are unique", () => {
  assert.ok(TOOLS.every((tool) => !isPanKey(`Key${tool.key}`)));
  assert.equal(new Set(TOOLS.map((tool) => tool.key)).size, TOOLS.length);
});

// Biên
test("diagonals are not faster and opposite keys cancel out", () => {
  const { x, y } = panStep(["KeyW", "KeyD"], 10);
  assert.ok(Math.abs(Math.hypot(x, y) - 9) < 1e-9);
  assert.deepEqual(panStep(["KeyA", "KeyD"], 10), { x: 0, y: 0 });
});

test("a long pause between frames does not jump far", () => {
  assert.deepEqual(panStep(["KeyS"], 60000), { x: 0, y: 45 });
});

// Negative
test("other keys and negative time do nothing", () => {
  for (const code of ["KeyQ", "", "toString"]) assert.equal(isPanKey(code), false);
  assert.deepEqual(panStep(["KeyQ"], 10), { x: 0, y: 0 });
  assert.deepEqual(panStep([], 10), { x: 0, y: 0 });
  assert.equal(Math.abs(panStep(["KeyS"], -5).y), 0);
});
