import test from "node:test";
import assert from "node:assert/strict";
import type { ShapeKind, ShapeNode } from "@drawteam/contract";
import { buildBlockNodes } from "../src/lib/canvas/blocks/build";
import { createNode } from "../src/lib/canvas/defaults";
import {
  adoptIntoFrames,
  buildHierarchy,
  clipAreas,
  dragLimits,
  visibleArea,
  withFollowers,
} from "../src/lib/canvas/hierarchy";
import { getBlock } from "../src/lib/canvas/library";
import { groupOf, membershipOf, parentRefOf, refOf } from "../src/lib/canvas/membership";

// Chạy: npx esbuild tests/hierarchy.test.ts --bundle --platform=node --format=esm | node --input-type=module
function shape(id: string, kind: ShapeKind, zIndex: number, box: number[], more = {}): ShapeNode {
  const [x, y, width, height] = box;
  return { ...createNode(kind, { x, y }, []), id, name: id, zIndex, width, height, ...more };
}
const inside = (id: string, parent: string) => ({ groupId: membershipOf(id, parent) });
const page = shape("page", "frame", 0, [0, 0, 500, 500]);
const parentOf = (nodes: ShapeNode[], ref: string) =>
  buildHierarchy(nodes).get(ref)?.parent?.ref ?? null;

// Happy path
test("a stored child stays in its parent wherever it is dragged", () => {
  const child = shape("a", "rect", 1, [10, 10, 50, 50], inside("a", "page"));
  assert.equal(parentOf([page, child], "a"), "page");
  assert.equal(parentOf([page, { ...child, x: 480 }], "a"), "page");
  assert.equal(parentOf([page, { ...child, x: 9000 }], "a"), "page");
});

test("the parent does not change what a node or a component is", () => {
  const single = shape("a", "rect", 1, [0, 0, 9, 9], inside("a", "page"));
  assert.deepEqual([groupOf(single), refOf(single), parentRefOf(single)], [null, "a", "page"]);
  const part = shape("b", "rect", 1, [0, 0, 9, 9], inside("card", "page"));
  assert.deepEqual([groupOf(part), refOf(part), parentRefOf(part)], ["card", "card", "page"]);
});

test("the part outside the parent is cut off, also while the parent is dragged", () => {
  const box = shape("box", "rect", 1, [400, 0, 200, 200], inside("box", "page"));
  const child = shape("a", "rect", 2, [380, 10, 50, 50], inside("a", "box"));
  const areas = clipAreas(buildHierarchy([page, box, child]));
  assert.equal(areas.has("page"), false);
  const expected = { left: 400, top: 0, right: 500, bottom: 200 };
  assert.deepEqual(visibleArea(areas.get("a")!, null), expected);
  const shift = { ids: new Set(["box", "a"]), dx: -100, dy: 0 };
  assert.deepEqual(visibleArea(areas.get("a")!, shift), { ...expected, left: 300 });
});

test("moving a container takes everything in it along", () => {
  const card = buildBlockNodes(getBlock("stat")!, { x: 20, y: 20 }, [page]);
  const child = shape("a", "rect", 90, [600, 0, 9, 9], inside("a", card[0].groupId!));
  const map = new Map([page, ...card, child].map((node) => [node.id, node]));
  assert.equal(withFollowers(["page"], map).length, card.length + 2);
  assert.deepEqual(withFollowers(["a"], map), ["a"]);
});

test("a component built on a frame holds shapes like a frame does", () => {
  const system = buildBlockNodes(getBlock("uc-boundary")!, { x: 0, y: 0 }, []);
  const useCase = shape("a", "rect", 50, [40, 80, 100, 50]);
  const map = new Map([...system, useCase].map((node) => [node.id, node]));
  assert.equal(parentOf([...system, useCase], "a"), refOf(system[0]));
  assert.ok(withFollowers([system[0].id], map).includes("a"));
});

// Biên
test("dragging stops while a strip is still visible in the parent", () => {
  const child = shape("a", "rect", 1, [100, 100, 50, 50], inside("a", "page"));
  const unit = buildHierarchy([page, child]).get("a")!;
  assert.deepEqual(dragLimits([unit]), { minX: -138, maxX: 388, minY: -138, maxY: 388 });
});

test("new shapes and old files take the frame they lie in", () => {
  const child = shape("a", "rect", 1, [10, 10, 50, 50]);
  assert.equal(parentOf([page, child], "a"), "page");
  assert.equal(adoptIntoFrames([child], [page])[0].groupId, "a@in:page");
  assert.equal(adoptIntoFrames([{ ...child, x: 480 }], [page])[0].groupId, null);
});

test("a shape taken out on purpose is not pulled back by position", () => {
  const child = shape("a", "rect", 1, [10, 10, 50, 50], inside("a", ""));
  assert.equal(parentOf([page, child], "a"), null);
});

// Negative
test("a deleted parent or a loop never hides or loses a shape", () => {
  const orphan = shape("a", "rect", 1, [900, 0, 50, 50], inside("a", "gone"));
  assert.equal(parentOf([page, orphan], "a"), null);
  assert.equal(clipAreas(buildHierarchy([page, orphan])).has("a"), false);
  const loop = [
    shape("x", "rect", 1, [0, 900, 50, 50], inside("x", "y")),
    shape("y", "rect", 2, [0, 900, 50, 50], inside("y", "x")),
  ];
  const parents = [parentOf(loop, "x"), parentOf(loop, "y")];
  assert.equal(parents.filter((parent) => parent === null).length, 1);
});

test("locked children and shapes without a parent are left alone", () => {
  const locked = shape("a", "rect", 1, [10, 10, 50, 50], { ...inside("a", "page"), locked: true });
  const map = new Map([page, locked].map((node) => [node.id, node]));
  assert.deepEqual(withFollowers(["page"], map), ["page"]);
  assert.equal(dragLimits([buildHierarchy([page]).get("page")!]).maxX, Infinity);
  assert.equal(
    visibleArea([{ anchorId: "p", bounds: { left: 5, top: 0, right: 5, bottom: 9 } }], null),
    null
  );
});
