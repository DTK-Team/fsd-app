import { layerPreview } from "../src/lib/canvas/layers";
import test from "node:test";
import assert from "node:assert/strict";
import type { ShapeKind, ShapeNode } from "@fsd/contract";
import { buildBlockNodes } from "../src/lib/canvas/blocks/build";
import { createNode } from "../src/lib/canvas/defaults";
import {
  ancestorsOfSelection,
  buildLayerTree,
  layerNodeIds,
  visibleLayerRows,
} from "../src/lib/canvas/layers";
import { getBlock } from "../src/lib/canvas/library";

// Chạy: npx esbuild tests/layers.test.ts --bundle --platform=node --format=esm | node --input-type=module
function shape(id: string, kind: ShapeKind, zIndex: number, box: number[], more = {}): ShapeNode {
  const [x, y, width, height] = box;
  return { ...createNode(kind, { x, y }, []), id, name: id, zIndex, width, height, ...more };
}
const ids = (items: { id: string }[]) => items.map((item) => item.id);
const page = shape("page", "frame", 0, [0, 0, 500, 500]);

// Happy path
test("frames hold the shapes inside them, topmost first", () => {
  const tree = buildLayerTree([
    page,
    shape("low", "rect", 1, [10, 10, 50, 50]),
    shape("high", "rect", 2, [10, 10, 50, 50]),
    shape("outside", "rect", 3, [900, 0, 50, 50]),
  ]);
  assert.deepEqual(ids(tree), ["outside", "page"]);
  assert.deepEqual(ids(tree[1].children), ["high", "low"]);
});

test("a composite block is one named row whose parts drop the shared prefix", () => {
  const nodes = buildBlockNodes(getBlock("stat")!, { x: 0, y: 0 }, []);
  const [item, ...others] = buildLayerTree(nodes);
  assert.deepEqual([others.length, item.label, item.icon], [0, "Chỉ số", "group"]);
  assert.equal(item.nodeIds.length, nodes.length);
  assert.ok(item.children.every((child) => !child.label.includes("Chỉ số · ")));
});

test("rows follow expansion and tint what is inside the selected row", () => {
  const tree = buildLayerTree([page, shape("a", "rect", 1, [0, 0, 9, 9])]);
  assert.equal(visibleLayerRows(tree, new Set(), new Set()).length, 1);
  const rows = visibleLayerRows(tree, new Set(["page"]), new Set(["page"]));
  assert.deepEqual(
    rows.map((row) => [row.item.id, row.depth, row.selected, row.inSelected]),
    [
      ["page", 0, true, false],
      ["a", 1, false, true],
    ]
  );
});

// Biên
test("nested frames use the innermost one, also when edges touch or shapes are locked", () => {
  const inner = shape("inner", "frame", 1, [0, 0, 200, 200], { locked: true });
  const edge = shape("edge", "rect", 2, [0, 0, 200, 200], { locked: true });
  const tree = buildLayerTree([page, inner, edge]);
  assert.deepEqual(ids(tree[0].children), ["inner"]);
  assert.deepEqual(ids(tree[0].children[0].children), ["edge"]);
  assert.deepEqual(layerNodeIds(tree[0]).sort(), ["edge", "inner", "page"]);
});

test("a text part keeps its group open, the whole group does not need to be", () => {
  const nodes = buildBlockNodes(getBlock("stat")!, { x: 0, y: 0 }, []);
  const tree = buildLayerTree(nodes);
  const text = nodes.find((node) => node.kind === "text")!;
  assert.deepEqual(ancestorsOfSelection(tree, new Set([text.id])), [tree[0].id]);
  assert.deepEqual(ancestorsOfSelection(tree, new Set(ids(nodes))), []);
});

// Negative
test("shapes below or partly outside a frame stay on their own", () => {
  const tree = buildLayerTree([
    page,
    shape("below", "rect", -1, [10, 10, 20, 20]),
    shape("half", "rect", 5, [490, 0, 50, 50]),
  ]);
  assert.deepEqual(ids(tree), ["half", "page", "below"]);
  assert.equal(tree[1].children.length, 0);
});

test("an empty board and nameless shapes do not break the tree", () => {
  assert.deepEqual(buildLayerTree([]), []);
  assert.deepEqual(ancestorsOfSelection([], new Set(["x"])), []);
  const [item] = buildLayerTree([shape("a", "rect", 0, [0, 0, 9, 9], { name: "" })]);
  assert.equal(item.label, "Rect");
  const [pair] = buildLayerTree([
    shape("b", "rect", 0, [0, 0, 9, 9], { groupId: "g" }),
    shape("c", "rect", 1, [0, 0, 9, 9], { groupId: "g" }),
  ]);
  assert.equal(pair.label, "Nhóm");
});

test("hình xem trước vẽ cả dây nối, giữ kiểu đường và ký hiệu đầu dây", () => {
  const nodes = buildBlockNodes(getBlock("link-curve-arrow")!, { x: 50, y: 60 }, []);
  const [item] = buildLayerTree(nodes);
  const [part] = layerPreview(item).parts;
  assert.equal(part.connector?.route, "curve");
  assert.equal(part.connector?.to.cap, "arrow");
  // Sát mép trên-trái của hình (lệch dưới 1px vì dây có bề dày).
  assert.ok(part.x >= 0 && part.x < 1 && part.y >= 0 && part.y < 1);
});

test("hình xem trước của frame thiết bị không in chuỗi kiểu máy", () => {
  const frame = { ...createNode("frame", { x: 0, y: 0 }, []), text: "device:phone" };
  const [item] = buildLayerTree([frame]);
  assert.equal(layerPreview(item).parts[0].text, "");
});
