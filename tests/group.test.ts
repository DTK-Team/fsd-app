import test from "node:test";
import assert from "node:assert/strict";
import { buildBlockNodes } from "../src/lib/canvas/blocks/build";
import { unionBounds } from "../src/lib/canvas/frame";
import {
  resizeFontFactor,
  rotateParts,
  scalePartFontSizes,
  scaleParts,
} from "../src/lib/canvas/group";
import { getBlock } from "../src/lib/canvas/library";

test("đổi cỡ component: các phần co giãn theo khung, đường kẻ giữ độ mảnh", () => {
  for (const id of ["card", "uc-actor"]) {
    const parts = buildBlockNodes(getBlock(id)!, { x: 10, y: 20 }, []);
    const from = unionBounds(parts);
    const to = { ...from, width: from.width * 2, height: from.height * 3 };
    const scaled = scaleParts(parts, from, to);
    const after = unionBounds(parts.map((node, i) => ({ ...node, ...scaled[i] })));
    assert.ok(Math.abs(after.width - to.width) < 3, id);
    assert.ok(Math.abs(after.height - to.height) < 3, id);
    parts.forEach((node, i) => {
      if (node.height <= 2) assert.equal(scaled[i].height, node.height, id);
    });
  }
});

test("xoay nhiều khối quanh tâm chung giữ nguyên kích thước và cộng góc xoay", () => {
  const parts = buildBlockNodes(getBlock("card")!, { x: 100, y: 100 }, []);
  const box = unionBounds(parts);
  const center = { x: box.left + box.width / 2, y: box.top + box.height / 2 };
  const rotated = rotateParts(parts, center, 90);
  assert.equal(rotated.length, parts.length);
  parts.forEach((node, i) => {
    assert.equal(rotated[i].width, node.width);
    assert.equal(rotated[i].height, node.height);
    assert.equal(rotated[i].rotation, ((Math.round(node.rotation + 90) % 360) + 360) % 360);
  });
});

test("scalePartFontSizes phóng cỡ chữ/icon theo khung và giữ nguyên khi chỉ kéo ngang", () => {
  const parts = buildBlockNodes(getBlock("card")!, { x: 0, y: 0 }, []);
  const from = unionBounds(parts);

  // Chỉ kéo ngang: giữ nguyên cỡ chữ
  assert.equal(resizeFontFactor(2, 1), null);
  const horizontalOnly = scalePartFontSizes(parts, from, { ...from, width: from.width * 2 });
  assert.equal(horizontalOnly.size, 0);

  // Kéo phóng to 2x cả 2 chiều: mọi phần chữ/nút đều tăng 2x cỡ chữ
  const doubled = scalePartFontSizes(parts, from, {
    ...from,
    width: from.width * 2,
    height: from.height * 2,
  });
  const textPart = parts.find((p) => p.kind === "text");
  assert.ok(textPart);
  assert.equal(doubled.get(textPart.id), textPart.style.fontSize * 2);
  // Hình chữ nhật trơn không có chữ thì không phát sinh cập nhật fontSize
  const plainRect = parts.find((p) => p.kind === "rect" && !p.text?.trim());
  assert.ok(plainRect);
  assert.equal(doubled.has(plainRect.id), false);
});
