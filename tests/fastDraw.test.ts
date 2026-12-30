import test from "node:test";
import assert from "node:assert/strict";
import type { ShapeNode } from "@fsd/contract";
import { fastModeOf, fitsInside, isUntransformed } from "../src/lib/canvas/fastDraw";

const rect = (patch: Partial<ShapeNode> = {}, style: Partial<ShapeNode["style"]> = {}) =>
  ({
    kind: "rect",
    rotation: 0,
    text: null,
    style: { borderRadius: 0, ...style },
    ...patch,
  }) as ShapeNode;

test("chỉ ô đơn giản mới được vẽ tắt", () => {
  assert.equal(fastModeOf(rect()), "group");
  assert.equal(fastModeOf(rect({ text: "Chữ" })), "box");
  assert.equal(fastModeOf(rect({ kind: "frame" })), "box");
  assert.equal(fastModeOf(rect({ kind: "frame", text: "device:phone" })), null);
  assert.equal(fastModeOf(rect({ kind: "button" })), null);
  assert.equal(fastModeOf(rect({ rotation: 15 })), null);
  assert.equal(fastModeOf(rect({}, { shadow: true })), null);
  assert.equal(fastModeOf(rect({}, { strokeStyle: "dashed" })), null);
});

test("khối đang bị kéo giãn hoặc xoay thì trả lại cho Konva vẽ", () => {
  const group = (scaleX = 1, scaleY = 1, rotation = 0) =>
    ({ scaleX: () => scaleX, scaleY: () => scaleY, rotation: () => rotation }) as never;
  assert.equal(isUntransformed(group()), true);
  assert.equal(isUntransformed(group(2)), false);
  assert.equal(isUntransformed(group(1, 0.5)), false);
  assert.equal(isUntransformed(group(1, 1, 30)), false);
});

test("chỉ bỏ cắt khi cả khối lẫn viền nằm gọn trong frame", () => {
  const area = { left: 0, top: 0, right: 100, bottom: 100 };
  assert.equal(fitsInside({ left: 10, top: 10, right: 50, bottom: 50 }, area, 2), true);
  assert.equal(fitsInside({ left: 0, top: 10, right: 50, bottom: 50 }, area, 2), false);
  assert.equal(fitsInside({ left: 80, top: 10, right: 120, bottom: 50 }, area, 0), false);
});
