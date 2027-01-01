import test from "node:test";
import assert from "node:assert/strict";
import { SHAPE_KINDS, type ShapeNode } from "@fsd/contract";
import { buildBlockNodes } from "../src/lib/canvas/blocks/build";
import { isConnector } from "../src/lib/canvas/connector";
import { withFollowers } from "../src/lib/canvas/hierarchy";
import { selectedGroups, withGroupMembers } from "../src/lib/canvas/group";
import { canEditText } from "../src/lib/canvas/textEdit";
import { BLOCK_LIBRARIES, filterCategories, findBlocks, getBlock } from "../src/lib/canvas/library";

// Chạy: npx esbuild tests/library.test.ts --bundle --platform=node --format=esm | node --input-type=module
const wireframe = BLOCK_LIBRARIES[0].categories;
const blocks = [
  ...new Set(BLOCK_LIBRARIES.flatMap((library) => library.categories).flatMap((c) => c.blocks)),
];
const idsOf = (items: { id: string }[]) => items.map((item) => item.id);

test("every shape kind can be placed from the library", () => {
  for (const kind of SHAPE_KINDS) {
    assert.ok(
      blocks.some((block) => block.parts.some((part) => part.kind === kind)),
      kind
    );
  }
});

test("block ids are unique and every category has blocks", () => {
  assert.equal(new Set(idsOf(blocks)).size, blocks.length);
  for (const { id, categories } of BLOCK_LIBRARIES) {
    assert.equal(categories[0].id, "common", id);
    for (const category of categories) assert.ok(category.blocks.length > 0, category.id);
  }
  for (const block of blocks) assert.equal(getBlock(block.id), block);
  assert.equal(getBlock("khong-ton-tai"), undefined);
});

test("every block builds nodes valid for contract v1", () => {
  for (const block of blocks) {
    const nodes = buildBlockNodes(block, { x: 10, y: 20 }, []);
    for (const node of nodes) {
      const members = nodes.filter((other) => other.groupId === node.groupId);
      if (node.groupId) assert.ok(members.length > 1, block.id);
    }
    if (nodes.length > 1 && !block.parts.some((part) => part.unit)) {
      assert.ok(
        nodes.every((node) => node.groupId && node.groupId === nodes[0].groupId),
        block.id
      );
    }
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

test("search stays inside the active library", () => {
  const [, usecase, cdm] = BLOCK_LIBRARIES;
  assert.deepEqual(idsOf(findBlocks(usecase.categories, "common", "tac nhan", true)), [
    "uc-actor",
    "uc-sample-basic",
  ]);
  assert.deepEqual(findBlocks(usecase.categories, "common", "thuc the", true), []);
  assert.equal(findBlocks(cdm.categories, "common", "weak entity", true)[0].id, "cdm-weak-entity");
  assert.deepEqual(findBlocks(cdm.categories, "common", "khong ton tai", true), []);
});

test("selecting one part selects its whole group only", () => {
  const card = buildBlockNodes(getBlock("card")!, { x: 0, y: 0 }, []);
  const rect = buildBlockNodes(getBlock("rect")!, { x: 0, y: 0 }, card);
  const map = new Map<string, ShapeNode>([...card, ...rect].map((node) => [node.id, node]));
  assert.equal(withGroupMembers([card[2].id], map).length, card.length);
  assert.deepEqual(withGroupMembers([rect[0].id], map), [rect[0].id]);
  assert.equal(selectedGroups([...map.keys()], map).length, 1);
  assert.equal(selectedGroups([card[0].id], map)[0].length, card.length);
});

test("only text parts of a component can be picked out for editing", () => {
  const actor = buildBlockNodes(getBlock("uc-actor")!, { x: 0, y: 0 }, []);
  assert.deepEqual(
    actor.filter(canEditText).map((node) => node.text),
    ["Tác nhân"]
  );
  const icon = buildBlockNodes(getBlock("icon-star")!, { x: 0, y: 0 }, []);
  assert.equal(canEditText(icon[0]), false);
  assert.equal(canEditText(undefined), false);
});

test("a frame carries a component only when all of it is inside", () => {
  const frame = buildBlockNodes(getBlock("frame")!, { x: 0, y: 0 }, []);
  const followers = (x: number) => {
    const actor = buildBlockNodes(getBlock("uc-actor")!, { x, y: 100 }, frame);
    const map = new Map([...frame, ...actor].map((node) => [node.id, node]));
    return withFollowers([frame[0].id], map).length - 1;
  };
  assert.equal(followers(100), 6);
  assert.equal(followers(20), 6); // nhãn chạm đúng mép trái
  assert.equal(followers(10), 0); // nhãn lòi ra ngoài: không kéo rời phần còn lại
  assert.equal(followers(-500), 0);
});

test("samples keep each component separate", () => {
  const nodes = buildBlockNodes(getBlock("uc-sample-include")!, { x: 0, y: 0 }, []);
  const single = nodes
    .filter((node) => !node.groupId && !isConnector(node))
    .map((node) => node.text);
  assert.deepEqual(single, ["Đăng bài", "Đăng nhập"]);
});
