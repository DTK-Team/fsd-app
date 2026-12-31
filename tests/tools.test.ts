import test from "node:test";
import assert from "node:assert/strict";
import { SHAPE_KINDS } from "@fsd/contract";
import { isConnector, readConnector } from "../src/lib/canvas/connector";
import {
  buildDrawnNode,
  constrainEnd,
  drawnBox,
  isDrawTool,
  toolForKey,
  TOOLS,
} from "../src/lib/canvas/tools";
import {
  fitTextSizePreservingWrap,
  isResponsiveTextNode,
  measureAutoTextSize,
  measureWrappedTextHeight,
  scaleFontSize,
} from "../src/lib/canvas/measureText";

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
test("dragging up-left gives the same box, clamped to 1..10000 px", () => {
  assert.deepEqual(drawnBox(at(100, 80), at(0, 0)), { x: 0, y: 0, width: 100, height: 80 });
  assert.deepEqual(drawnBox(at(0, 0), at(0, 0)), { x: 0, y: 0, width: 1, height: 1 });
  assert.deepEqual(drawnBox(at(0, 0), at(20000, 15000)), {
    x: 0,
    y: 0,
    width: 10000,
    height: 10000,
  });
});

test("a plain click uses the default size and text keeps one full line", () => {
  assert.equal(buildDrawnNode("rect", at(5, 5), null, [])?.width, 160);
  const clickedText = buildDrawnNode("text", at(5, 5), null, [])!;
  assert.equal(clickedText.style.fontSize, 16);
  assert.equal(clickedText.height, 16);
  const text = buildDrawnNode("text", at(0, 0), at(300, 5), [])!;
  assert.deepEqual([text.width, text.height], [300, 16]);
});

// Negative
test("unknown keys and non-drawing tools do nothing", () => {
  assert.equal(toolForKey("KeyT"), "text");
  assert.equal(toolForKey("KeyZ"), null);
  assert.equal(toolForKey("Digit1"), null);
  assert.equal(isDrawTool("select") || isDrawTool("hand"), false);
});

test("responsive text scales fontSize cleanly and fits box height to fontSize", () => {
  const node = buildDrawnNode("text", at(10, 10), null, [])!;
  assert.equal(isResponsiveTextNode(node), true);
  assert.equal(isResponsiveTextNode({ ...node, groupId: "g1" }), false);

  assert.equal(scaleFontSize(16, 2), 32);
  assert.equal(scaleFontSize(16, 0.2), 8);
  assert.equal(scaleFontSize(128, 3), 256);

  const singleLine = measureAutoTextSize("Xin chào", { fontSize: 16 });
  assert.equal(singleLine.height, 16);
  const twoLines = measureAutoTextSize("Dòng 1\nDòng 2", { fontSize: 24 });
  assert.equal(twoLines.height, 48);

  // Kéo ngang thu hẹp khung -> tự xuống dòng và giữ nguyên chiều ngang khi sửa chữ
  const wrappedH = measureWrappedTextHeight("Một đoạn chữ rất dài để xuống dòng", 80, {
    fontSize: 16,
  });
  assert.ok(wrappedH > 16);
  const keptWrap = fitTextSizePreservingWrap(
    "Một đoạn chữ rất dài để xuống dòng thêm nữa",
    "Một đoạn chữ rất dài để xuống dòng",
    80,
    { fontSize: 16 }
  );
  assert.equal(keptWrap.width, 80);
  assert.ok(keptWrap.height > 16);

  // Luôn kẹp trong giới hạn 1..10000 px kể cả khi chữ rất dài ở cỡ chữ tối đa
  const huge = measureAutoTextSize("A".repeat(120), { fontSize: 256 });
  assert.ok(huge.width <= 10000 && huge.height <= 10000);
  const tall = measureWrappedTextHeight("word ".repeat(300), 10, { fontSize: 256 });
  assert.ok(tall <= 10000);
});
