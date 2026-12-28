import { test } from "node:test";
import assert from "node:assert/strict";
import { revealDelays, REVEAL_SPREAD_MS } from "../src/lib/canvas/reveal";

test("revealDelays spreads from the center outward", () => {
  const delays = revealDelays(
    [
      { x: 0, y: 0 },
      { x: 50, y: 0 },
      { x: 100, y: 0 },
    ],
    { x: 0, y: 0 }
  );
  assert.deepEqual(delays, [0, REVEAL_SPREAD_MS / 2, REVEAL_SPREAD_MS]);
  // Cụm nằm lệch xa tâm vẫn trải đủ khoảng trễ.
  const offCenter = [
    { x: 1000, y: 0 },
    { x: 1100, y: 0 },
  ];
  assert.deepEqual(revealDelays(offCenter, { x: 0, y: 0 }), [0, REVEAL_SPREAD_MS]);
  assert.deepEqual(revealDelays([{ x: 5, y: 5 }], { x: 5, y: 5 }), [0]);
});
