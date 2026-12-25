import test from "node:test";
import assert from "node:assert/strict";
import { gridPositions, nextGridOffset } from "../src/lib/canvas/grid";

// Chạy: npx esbuild tests/grid.test.ts --bundle --platform=node --format=esm | node --input-type=module

// Happy path
test("zooming leaves the grid still, panning moves it along", () => {
  const offset = { x: 5, y: 7 };
  const view = { x: 100, y: 50, scale: 1 };
  assert.deepEqual(nextGridOffset(offset, view, { x: -300, y: 9, scale: 4 }), offset);
  assert.deepEqual(nextGridOffset(offset, view, { x: 110, y: 45, scale: 1 }), { x: 15, y: 2 });
});

test("dots are evenly spaced on whole pixels", () => {
  assert.deepEqual(gridPositions(0, 72, 24, 1), [0, 24, 48]);
  assert.deepEqual(gridPositions(0, 72, 24, 2), [0, 48, 96]);
});

// Biên
test("negative, fractional and far offsets still start inside the first cell", () => {
  assert.deepEqual(gridPositions(-1, 48, 24, 1), [23, 47]);
  assert.deepEqual(gridPositions(24 * 1000 + 3.7, 48, 24, 1), [3, 27]);
});

// Negative
test("an empty area or an invalid spacing draws nothing", () => {
  assert.deepEqual(gridPositions(0, 0, 24, 1), []);
  for (const spacing of [0, -24, NaN]) assert.deepEqual(gridPositions(0, 100, spacing, 1), []);
});
