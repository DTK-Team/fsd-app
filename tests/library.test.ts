import test from "node:test";
import assert from "node:assert/strict";
import { SHAPE_KINDS, type ShapeNode } from "@drawteam/contract";
import { buildBlockNodes } from "../src/lib/canvas/blocks/build";
import { selectedGroups, withGroupMembers } from "../src/lib/canvas/group";
import { BLOCK_LIBRARIES, filterCategories, findBlocks, getBlock } from "../src/lib/canvas/library";

// Chạy: npx esbuild tests/library.test.ts --bundle --platform=node --format=esm | node --input-type=module
const wireframe = BLOCK_LIBRARIES[0].categories;
const blocks = [...new Set(wireframe.flatMap((category) => category.blocks))];
const idsOf = (items: { id: string }[]) => items.map((item) => item.id);

test("every v1 shape kind stays available as a single block", () => {
  for (const kind of SHAPE_KINDS) assert.equal(getBlock(kind)?.parts.length, 1);
});

test("block ids are unique and every category has blocks", () => {
  assert.equal(new Set(idsOf(blocks)).size, blocks.length);
  for (const category of wireframe) assert.ok(category.blocks.length > 0, category.id);
});

test("every block builds nodes valid for contract v1", () => {
  for (const block of blocks) {
    const nodes = buildBlockNodes(block, { x: 10, y: 20 }, []);
    const groupIds = new Set(nodes.map((node) => node.groupId));
    assert.equal(groupIds.size, 1, block.id);
    assert.equal(Boolean(nodes[0].groupId), nodes.length > 1, block.id);
    nodes.forEach((node, i) => {
      assert.ok((SHAPE_KINDS as readonly string[]).includes(node.kind), block.id);
      assert.ok(node.width > 0 && node.height > 0, block.id);
      assert.ok([node.x, node.y, node.rotation].every(Number.isFinite), block.id);
      assert.ok((node.text ?? "").length <= 200, block.id);
      assert.equal(node.zIndex, i, block.id);
    });
  }
});

test("search ignores Vietnamese diacritics and accepts English names", () => {
  assert.deepEqual(idsOf(findBlocks(wireframe, "common", "hop thoai", true)), ["modal"]);
  assert.deepEqual(idsOf(findBlocks(wireframe, "text", "accordion", true)), ["accordion"]);
  assert.deepEqual(findBlocks(wireframe, "text", "accordion", false), []);
  assert.deepEqual(idsOf(filterCategories(wireframe, "dieu")), ["controls", "navigation"]);
});

test("selecting one part selects its whole group only", () => {
  const card = buildBlockNodes(getBlock("card")!, { x: 0, y: 0 }, []);
  const rect = buildBlockNodes(getBlock("rect")!, { x: 0, y: 0 }, card);
  const map = new Map<string, ShapeNode>([...card, ...rect].map((node) => [node.id, node]));
  assert.equal(withGroupMembers([card[2].id], map).length, card.length);
  assert.deepEqual(withGroupMembers([rect[0].id], map), [rect[0].id]);
  assert.equal(selectedGroups([...map.keys()], map).length, 1);
  assert.equal(selectedGroups([card[0].id], map).length, 0);
});
