import { test } from "node:test";
import assert from "node:assert/strict";
import { buildBlockNodes } from "../src/lib/canvas/blocks/build";
import {
  columnKeys,
  entityHeight,
  isEntity,
  readEntity,
  writeEntity,
  entityMetrics,
  entityTextAt,
} from "../src/lib/canvas/entity";
import { getBlock } from "../src/lib/canvas/library";
import { resizeWithText } from "../src/lib/canvas/resizeText";

const create = (id = "cdm-entity") => buildBlockNodes(getBlock(id)!, { x: 0, y: 0 }, []);

test("thực thể là một khối, tên lớp theo tên thực thể, có khóa chính", () => {
  const nodes = create();
  assert.equal(nodes.length, 1);
  assert.ok(isEntity(nodes[0]));
  assert.equal(nodes[0].name, "Thực thể");
  assert.equal(columnKeys(readEntity(nodes[0].text).columns[0]), "PK");
});

test("ghi rồi đọc lại giữ nguyên; dữ liệu hỏng thành thực thể rỗng", () => {
  const entity = { name: "Lớp", columns: [{ name: "MaLop", type: "Text", pk: true, fk: true }] };
  assert.deepEqual(readEntity(writeEntity(entity)), entity);
  assert.deepEqual(readEntity("entity:{hỏng"), { name: "", columns: [] });
});

test("kéo góc thì cỡ chữ phóng theo, kéo ngang thì giữ", () => {
  const [node] = create();
  const corner = resizeWithText(node, node.width * 2, node.height * 2);
  assert.equal(corner.fontSize, node.style.fontSize * 2);
  assert.equal(corner.height, entityHeight(readEntity(node.text), corner.fontSize!));
  const side = resizeWithText(node, node.width * 2, node.height);
  assert.equal(side.fontSize, node.style.fontSize);
  assert.equal(side.height, node.height);
});

test("bấm đúng vào chữ thì biết ô nào, bấm chỗ trống hay cột khóa thì không", () => {
  const entity = {
    name: "SV",
    columns: [{ name: "Mã", type: "Integer", pk: true }],
  };
  const measure = (text: string) => text.length * 8;
  const hit = (x: number, y: number) => entityTextAt(entity, 300, 13, { x, y }, measure);
  const { header, row, padding } = entityMetrics(13);
  const middle = header + padding / 2 + row / 2;
  assert.deepEqual(hit(150, header / 2), { field: "title" });
  assert.equal(hit(10, header / 2), null);
  assert.deepEqual(hit(46, middle), { field: "name", index: 0 });
  assert.deepEqual(hit(240, middle), { field: "type", index: 0 });
  assert.equal(hit(10, middle), null);
  assert.equal(hit(150, middle), null);
  assert.equal(hit(46, middle + row), null);
});

test("kéo thực thể cực lớn hay cực nhỏ thì cỡ chữ và cỡ khối vẫn trong giới hạn", () => {
  const [node] = buildBlockNodes(getBlock("cdm-entity")!, { x: 0, y: 0 }, []);
  for (const [width, height] of [
    [90_000, 50_000],
    [10, 10],
  ]) {
    const box = resizeWithText(node, width, height);
    assert.ok(box.fontSize! >= 8 && box.fontSize! <= 256, `fontSize ${box.fontSize}`);
    assert.ok(box.width <= 10_000 && box.height >= 1 && box.height <= 10_000);
  }
});
