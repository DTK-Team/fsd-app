import test from "node:test";
import assert from "node:assert/strict";
import { clampAnchor, fitMap, mapToWorld, unionOf } from "../src/lib/canvas/minimap";

test("the map fits the drawing and converts clicks back", () => {
  const world = unionOf([{ left: -1000, top: 0, right: 0, bottom: 500 }], {
    left: 0,
    top: 0,
    right: 1000,
    bottom: 500,
  });
  const map = fitMap(world, 200, 140, 8);

  assert.equal(map.scale, 184 / 2000);
  assert.deepEqual(mapToWorld({ x: 100, y: 70 }, map), { x: 0, y: 250 });
});

test("a dragged map stays inside the canvas and clear of the ruler", () => {
  const map = { width: 218, height: 158 };
  const host = { width: 800, height: 600 };

  assert.deepEqual(clampAnchor({ right: -50, bottom: 9999 }, map, host, 20), {
    right: 8,
    bottom: 414,
  });
  // Cửa sổ quá hẹp: dính vào góc thay vì ra số âm.
  assert.deepEqual(clampAnchor({ right: 300, bottom: 300 }, map, { width: 100, height: 100 }), {
    right: 8,
    bottom: 8,
  });
});
