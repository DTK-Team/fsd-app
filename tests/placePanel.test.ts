import test from "node:test";
import assert from "node:assert/strict";
import { placePanel } from "../src/lib/canvas/placePanel";

// Chạy: npx esbuild tests/placePanel.test.ts --bundle --platform=node --format=esm | node --input-type=module
const panel = { width: 442, height: 220 };
const view = { width: 850, height: 700 };

test("bảng sửa không đè lên khối dù khối nằm ở đâu, miễn là còn chỗ", () => {
  for (let x = 0; x <= 550; x += 50) {
    for (let y = 60; y <= 500; y += 40) {
      const target = { left: x, top: y, right: x + 280, bottom: y + 130 };
      const { left, top } = placePanel(target, panel, view);
      const overlaps =
        left < target.right &&
        left + panel.width > target.left &&
        top < target.bottom &&
        top + panel.height > target.top;
      const room = view.height - target.bottom >= 244 || target.top >= 292;
      if (room) assert.equal(overlaps, false, `x=${x} y=${y}`);
    }
  }
});
