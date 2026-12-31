import test from "node:test";
import assert from "node:assert/strict";
import type { ShapeNode } from "@fsd/contract";
import { normalizeHexColor } from "../src/lib/format.ts";
import {
  buildTransformCommand,
  computeConstrainedSize,
  hasTextSupport,
  readSharedValue,
  validateAngle,
  validateDimension,
  validateOpacityPercent,
  validateTextContent,
} from "../src/lib/inspector/propertyUtils.ts";

function makeNode(overrides: Partial<ShapeNode> = {}): ShapeNode {
  return {
    id: "n1",
    kind: "rect",
    x: 10,
    y: 20,
    width: 120,
    height: 60,
    rotation: 0,
    zIndex: 1,
    locked: false,
    visible: true,
    name: "Rect",
    style: {
      fill: "#FFFFFF",
      stroke: "#18181B",
      strokeWidth: 1,
      borderRadius: 0,
      fontSize: 14,
      color: "#09090B",
      opacity: 1,
    },
    ...overrides,
  };
}

test("readSharedValue detects uniform vs mixed values across selected nodes", () => {
  const a = makeNode({ id: "a", width: 200 });
  const b = makeNode({ id: "b", width: 200 });
  const c = makeNode({ id: "c", width: 320 });

  assert.deepEqual(
    readSharedValue([a, b], (n) => n.width),
    { mixed: false, value: 200 }
  );
  assert.deepEqual(
    readSharedValue([a, c], (n) => n.width),
    { mixed: true, value: undefined }
  );
});

test("validateDimension enforces 1..10000 px", () => {
  assert.deepEqual(validateDimension("240"), { ok: true, value: 240 });
  assert.deepEqual(validateDimension("1"), { ok: true, value: 1 });
  assert.deepEqual(validateDimension("10000"), { ok: true, value: 10000 });
  assert.deepEqual(validateDimension("0"), {
    ok: false,
    error: "Kích thước phải từ 1 đến 10000 px.",
  });
  assert.deepEqual(validateDimension("10001"), {
    ok: false,
    error: "Kích thước phải từ 1 đến 10000 px.",
  });
  assert.deepEqual(validateDimension("abc"), {
    ok: false,
    error: "Kích thước phải từ 1 đến 10000 px.",
  });
});

test("validateOpacityPercent enforces 0..100 and converts to 0..1", () => {
  assert.deepEqual(validateOpacityPercent("50"), { ok: true, value: 0.5 });
  assert.deepEqual(validateOpacityPercent("100"), { ok: true, value: 1 });
  assert.deepEqual(validateOpacityPercent("0"), { ok: true, value: 0 });
  assert.deepEqual(validateOpacityPercent("120"), {
    ok: false,
    error: "Chỉ nhận giá trị 0% – 100%.",
  });
  assert.deepEqual(validateOpacityPercent("-5"), {
    ok: false,
    error: "Chỉ nhận giá trị 0% – 100%.",
  });
});

test("validateTextContent enforces max 200 characters", () => {
  assert.equal(validateTextContent("Xin chào tiếng Việt"), null);
  assert.equal(validateTextContent("a".repeat(200)), null);
  assert.equal(validateTextContent("a".repeat(201)), "Nội dung không được vượt quá 200 ký tự.");
});

test("buildTransformCommand updates only unlocked nodes and preserves other fields", () => {
  const unlocked = makeNode({ id: "u1", x: 10, y: 20, width: 100, height: 50, rotation: 15 });
  const locked = makeNode({ id: "l1", x: 30, y: 40, width: 100, height: 50, locked: true });

  const cmd = buildTransformCommand([unlocked, locked], "width", 240);
  assert.deepEqual(cmd, {
    type: "CommitTransform",
    transforms: [{ id: "u1", x: 10, y: 20, width: 240, height: 50, rotation: 15 }],
  });
  assert.equal(buildTransformCommand([locked], "width", 240), null);
});

test("hasTextSupport matches the 4 text-capable v1 shapes", () => {
  assert.equal(hasTextSupport("text"), true);
  assert.equal(hasTextSupport("button"), true);
  assert.equal(hasTextSupport("input"), true);
  assert.equal(hasTextSupport("navbar"), true);
  assert.equal(hasTextSupport("frame"), false);
  assert.equal(hasTextSupport("rect"), false);
  assert.equal(hasTextSupport("image"), false);
});

test("validateAngle accepts finite degrees and rejects non-numeric strings", () => {
  assert.deepEqual(validateAngle("45"), { ok: true, value: 45 });
  assert.deepEqual(validateAngle("-90"), { ok: true, value: -90 });
  assert.equal(validateAngle("abc").ok, false);
});

test("computeConstrainedSize scales the opposite dimension proportionally within 1..10000px", () => {
  assert.deepEqual(computeConstrainedSize(200, 100, "width", 400), { width: 400, height: 200 });
  assert.deepEqual(computeConstrainedSize(200, 100, "height", 50), { width: 100, height: 50 });
  assert.deepEqual(computeConstrainedSize(200, 100, "width", 10), { width: 10, height: 5 });
  assert.deepEqual(computeConstrainedSize(200, 100, "width", 1), { width: 1, height: 1 });
  assert.deepEqual(computeConstrainedSize(100, 200, "width", 8000), { width: 8000, height: 10000 });
});

test("buildTransformCommand supports rotation updates", () => {
  const node = makeNode({ id: "r1", rotation: 0 });
  assert.deepEqual(buildTransformCommand([node], "rotation", 45), {
    type: "CommitTransform",
    transforms: [{ id: "r1", x: 10, y: 20, width: 120, height: 60, rotation: 45 }],
  });
});

test("normalizeHexColor validates #RGB and #RRGGBB and rejects garbage", () => {
  assert.equal(normalizeHexColor("#2563eb"), "#2563EB");
  assert.equal(normalizeHexColor("#fff"), "#FFF");
  assert.equal(normalizeHexColor("abc"), null);
  assert.equal(normalizeHexColor("#12"), null);
});
