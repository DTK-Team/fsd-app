import test from "node:test";
import assert from "node:assert/strict";
import {
  DEVICES,
  deviceShapes,
  deviceSnapAreas,
  deviceText,
  readDevice,
} from "../src/lib/canvas/device";
import { buildSnapIndex, snapMove, thresholdsAt } from "../src/lib/canvas/snapping";

test("a frame remembers its device in text", () => {
  assert.equal(readDevice({ kind: "frame", text: deviceText("phone") }), "phone");
  assert.equal(readDevice({ kind: "frame", text: null }), null);
  assert.equal(readDevice({ kind: "frame", text: "device:toaster" }), null);
  assert.equal(readDevice({ kind: "rect", text: deviceText("phone") }), null);
});

test("every device draws inside its box at any size", () => {
  for (const { id, width, height } of DEVICES) {
    for (const scale of [1, 0.5]) {
      for (const { type, config } of deviceShapes(id, width * scale, height * scale)) {
        if (type !== "rect") continue;
        const { x, y, width: w, height: h } = config as Record<string, number>;
        assert.ok(x >= 0 && y >= 0, id);
        assert.ok(x + w <= width * scale + 1e-6 && y + h <= height * scale + 1e-6, id);
      }
    }
  }
});

test("khối hít theo mép dưới thanh địa chỉ và mép phải thanh bên", () => {
  const [screen] = deviceSnapAreas("browser", { x: 100, y: 200, width: 1280, height: 800 });
  assert.equal(screen.top, 252);
  const index = buildSnapIndex([], null, [screen]);
  const moved = snapMove({ left: 400, top: 255, right: 500, bottom: 300 }, index, thresholdsAt(1));
  assert.equal(moved.dy, -3);

  const [content] = deviceSnapAreas("car", { x: 0, y: 0, width: 640, height: 240 });
  assert.equal(content.left, 48);
});
