import assert from "node:assert/strict";
import { test } from "node:test";
import { screenToWorld, worldToScreen } from "../src/lib/canvas/view";

test("con trỏ gửi đi vẫn trỏ đúng chỗ trên bản vẽ ở máy zoom và cuộn khác", () => {
  const sender = { scale: 2, x: 100, y: 40 };
  const receiver = { scale: 0.5, x: -30, y: 10 };
  const world = screenToWorld({ x: 300, y: 240 }, sender);
  assert.deepEqual(world, { x: 100, y: 100 });
  assert.deepEqual(worldToScreen(world, receiver), { x: 20, y: 60 });
});
