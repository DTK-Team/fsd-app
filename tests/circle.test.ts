import assert from "node:assert/strict";
import test from "node:test";
import { buildBlockNodes } from "../src/lib/canvas/blocks/build";
import { getBlock } from "../src/lib/canvas/library";
import { isEllipseShape } from "../src/lib/canvas/shapes";

test("lớp của hình tròn tên Circle, elip tên Ellipse", () => {
  const circle = buildBlockNodes(getBlock("circle")!, { x: 0, y: 0 }, []);
  const ellipse = buildBlockNodes(getBlock("ellipse")!, { x: 0, y: 0 }, circle);
  assert.equal(circle[0].name, "Circle 1");
  assert.match(ellipse[0].name, /^Ellipse /);
});

test("hình tròn vẫn tròn khi kéo to, không phải ô vuông bo góc cố định", () => {
  const [node] = buildBlockNodes(getBlock("circle")!, { x: 0, y: 0 }, []);
  assert.equal(node.width, node.height);
  assert.equal(node.kind, "ellipse");
});

test("mẫu hình cơ bản là một khối đúng loại, không ghép từ các thanh kẻ", () => {
  const presets = { triangle: "triangle", polygon: "hexagon", diamond: "diamond", star: "star" };
  for (const [id, kind] of Object.entries(presets)) {
    const parts = getBlock(id)!.parts;
    assert.deepEqual(
      parts.map((part) => part.kind),
      [kind],
      id
    );
  }
});

test("khối trong file cũ lưu bằng bo góc mức elip vẫn được coi là elip", () => {
  assert.ok(isEllipseShape({ kind: "rect", style: { borderRadius: 9999 } }));
  assert.ok(!isEllipseShape({ kind: "rect", style: { borderRadius: 60 } }));
});
