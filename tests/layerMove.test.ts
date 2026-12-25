import test from "node:test";
import assert from "node:assert/strict";
import type { ShapeKind, ShapeNode } from "@drawteam/contract";
import { buildBlockNodes } from "../src/lib/canvas/blocks/build";
import { createNode } from "../src/lib/canvas/defaults";
import {
  LAYER_MOVE_ERRORS,
  planLayerMove,
  type DropPosition,
  type LayerMovePlan,
} from "../src/lib/canvas/layerMove";
import { buildLayerTree, type LayerItem } from "../src/lib/canvas/layers";
import { getBlock } from "../src/lib/canvas/library";

// Chạy: npx esbuild tests/layerMove.test.ts --bundle --platform=node --format=esm | node --input-type=module
function shape(id: string, kind: ShapeKind, zIndex: number, box: number[], more = {}): ShapeNode {
  const [x, y, width, height] = box;
  return { ...createNode(kind, { x, y }, []), id, name: id, zIndex, width, height, ...more };
}
const small = (id: string, zIndex: number, x = 600) => shape(id, "rect", zIndex, [x, 0, 50, 50]);
const stat = () =>
  buildBlockNodes(getBlock("stat")!, { x: 1000, y: 0 }, []).map((node, i) => ({
    ...node,
    zIndex: 10 + i,
  }));

const plan = (nodes: ShapeNode[], itemId: string, targetId: string, position: DropPosition) =>
  planLayerMove(nodes, buildLayerTree(nodes), { itemId, targetId, position });

/** Áp kế hoạch rồi dựng lại cây, để kiểm kết quả người dùng nhìn thấy. */
function apply(nodes: ShapeNode[], result: LayerMovePlan | string | null): ShapeNode[] {
  assert.ok(result && typeof result !== "string", String(result));
  return nodes.map((node) => ({
    ...node,
    x: node.x + (result.shift?.ids.has(node.id) ? result.shift.dx : 0),
    y: node.y + (result.shift?.ids.has(node.id) ? result.shift.dy : 0),
    zIndex: result.zChanges.find((change) => change.id === node.id)?.zIndex ?? node.zIndex,
    groupId: result.memberships.find((change) => change.id === node.id)?.groupId ?? node.groupId,
  }));
}
const names = (items: LayerItem[]): string =>
  items
    .map((item) => item.id + (item.children.length > 0 ? `(${names(item.children)})` : ""))
    .join(" ");
const treeOf = (nodes: ShapeNode[]) => names(buildLayerTree(nodes));

// Happy path
test("a row lands where it is dropped", () => {
  const nodes = [small("a", 0), small("b", 1), small("c", 2), small("d", 3)];
  assert.equal(treeOf(nodes), "d c b a");
  assert.equal(treeOf(apply(nodes, plan(nodes, "a", "d", "before"))), "a d c b");
  assert.equal(treeOf(apply(nodes, plan(nodes, "a", "c", "after"))), "d c a b");
  assert.equal(treeOf(apply(nodes, plan(nodes, "d", "a", "after"))), "c b a d");
});

test("dropping into a frame moves the shape inside, dropping out leaves it in place", () => {
  const nodes = [shape("page", "frame", 0, [0, 0, 500, 500]), small("a", 1)];
  const inside = apply(nodes, plan(nodes, "a", "page", "inside"));
  assert.equal(treeOf(inside), "page(a)");
  assert.equal(inside[1].x, 450);
  const outside = apply(inside, plan(inside, "a", "page", "before"));
  assert.equal(treeOf(outside), "a page");
  assert.equal(outside[1].x, 450);
});

test("a shape can join a component and leave it again", () => {
  const nodes = [...stat(), small("a", 50)];
  const group = nodes[0].groupId!;
  const joined = apply(nodes, plan(nodes, "a", group, "inside"));
  const [item, ...others] = buildLayerTree(joined);
  assert.deepEqual([others.length, item.label, item.children[0].id], [0, "Chỉ số", "a"]);
  assert.equal(item.nodeIds.includes("a"), false); // nằm trong, nhưng không thành phần của component
  assert.equal(joined.at(-1)?.x, 1000); // dời vào vùng nhìn thấy
  const left = apply(joined, plan(joined, "a", group, "before"));
  assert.equal(buildLayerTree(left).length, 2);
});

test("components and plain boxes can hold other components", () => {
  const parts = stat();
  const other = buildBlockNodes(getBlock("uc-actor")!, { x: 0, y: 900 }, parts);
  const box = shape("box", "rect", 90, [0, 0, 400, 400]);
  const nodes = [...parts, ...other, box];
  const [a, b] = [parts[0].groupId!, other[0].groupId!];
  const nested = apply(nodes, plan(nodes, b, a, "inside"));
  assert.equal(buildLayerTree(nested).length, 2);
  const boxed = apply(nested, plan(nested, a, "box", "inside"));
  const [root, ...rest] = buildLayerTree(boxed);
  assert.deepEqual([rest.length, root.id, root.children[0].id], [0, "box", a]);
  assert.equal(plan(boxed, "box", b, "inside"), null); // không lồng khối vào chính con nó
});

// Biên
test("only the shapes that must change get a new zIndex", () => {
  const nodes = [small("a", 0), small("b", 10), small("c", 20)];
  const result = plan(nodes, "a", "b", "before") as LayerMovePlan;
  assert.deepEqual(result.zChanges, [{ id: "a", zIndex: 11 }]);
});

test("a frame carries its content when it is reordered", () => {
  const nodes = [
    shape("page", "frame", 0, [0, 0, 500, 500]),
    shape("in", "rect", 1, [10, 10, 50, 50]),
    small("top", 2),
  ];
  assert.equal(treeOf(apply(nodes, plan(nodes, "page", "top", "before"))), "page(in) top");
});

test("a shape larger than its new parent lines up with the top left corner", () => {
  const nodes = [
    shape("page", "frame", 0, [0, 0, 100, 100]),
    shape("big", "rect", 1, [300, 500, 400, 20]),
  ];
  const moved = apply(nodes, plan(nodes, "big", "page", "inside"));
  assert.deepEqual([treeOf(moved), moved[1].x, moved[1].y], ["page(big)", 0, 80]);
});

test("reordering a shape that lies over a frame does not put it inside", () => {
  const nodes = [
    shape("a", "rect", 0, [10, 10, 50, 50]),
    shape("page", "frame", 1, [0, 0, 500, 500]),
  ];
  assert.equal(treeOf(apply(nodes, plan(nodes, "a", "page", "before"))), "a page");
});

// Negative
test("moves that would break a component or a lock are refused", () => {
  const parts = stat();
  const page = shape("page", "frame", 0, [0, 0, 100, 100]);
  const big = shape("big", "rect", 60, [0, 500, 400, 20]);
  const nodes = [page, ...parts, big];
  assert.equal(plan(nodes, parts[0].id, "big", "before"), LAYER_MOVE_ERRORS.lockedPart);
  const locked = nodes.map((node) => ({ ...node, locked: true }));
  assert.equal(plan(locked, "big", "page", "before"), LAYER_MOVE_ERRORS.locked);
  const lockedPage = nodes.map((node) => ({ ...node, locked: node.id === "page" }));
  assert.equal(plan(lockedPage, "big", "page", "inside"), LAYER_MOVE_ERRORS.lockedFrame);
});

test("dropping on itself, inside itself or in the same place does nothing", () => {
  const nodes = [
    shape("page", "frame", 0, [0, 0, 500, 500]),
    shape("in", "rect", 1, [10, 10, 50, 50]),
    small("top", 2),
  ];
  assert.equal(plan(nodes, "page", "page", "inside"), null);
  assert.equal(plan(nodes, "page", "in", "before"), null);
  assert.equal(plan(nodes, "top", "page", "before"), null);
  assert.equal(plan(nodes, "gone", "page", "before"), null);
  assert.equal(plan(nodes, "in", "page", "inside"), null);
});
