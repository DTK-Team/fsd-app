import { test } from "node:test";
import assert from "node:assert/strict";
import { buildBlockNodes } from "../src/lib/canvas/blocks/build";
import {
  columnKeys,
  entityHeight,
  isEntity,
  readEntity,
  writeEntity,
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
