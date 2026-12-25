import test from "node:test";
import assert from "node:assert/strict";
import type { ShapeNode } from "@drawteam/contract";
import { buildBlockNodes } from "../src/lib/canvas/blocks/build";
import { selectedGroups, withGroupMembers } from "../src/lib/canvas/group";
import {
  buildHierarchy,
  clipAreas,
  dragLimits,
  unitOf,
  withFollowers,
} from "../src/lib/canvas/hierarchy";
import { LAYER_MOVE_ERRORS, planLayerMove } from "../src/lib/canvas/layerMove";
import { buildLayerTree } from "../src/lib/canvas/layers";
import { getBlock } from "../src/lib/canvas/library";
import {
  bodyOf,
  freedomOf,
  groupCommands,
  groupOf,
  parentRefOf,
  withFreedom,
  withParent,
  type Freedom,
} from "../src/lib/canvas/membership";

// Chạy: npx esbuild tests/parts.test.ts --bundle --platform=node --format=esm | node --input-type=module
const modal = () => buildBlockNodes(getBlock("modal")!, { x: 0, y: 0 }, []);
const byId = (nodes: ShapeNode[]) => new Map(nodes.map((node) => [node.id, node]));
/** Hộp thoại có một nút đã được mở khóa. */
function unlocked(freedom: Freedom = "free") {
  const nodes = modal();
  const at = nodes.findLastIndex((node) => node.kind === "button");
  nodes[at] = { ...nodes[at], groupId: withFreedom(nodes[at], freedom) };
  return { nodes, map: byId(nodes), button: nodes[at], body: bodyOf(nodes) };
}

// Happy path
test("a new component shows its parts locked but is not locked itself", () => {
  const [item] = buildLayerTree(modal());
  assert.equal(item.locked, false);
  assert.ok(item.children.length > 3 && item.children.every((part) => part.locked));
});

test("an unlocked part is on its own, the rest still moves as one", () => {
  const { nodes, map, button, body } = unlocked();
  assert.deepEqual(withGroupMembers([button.id], map), [button.id]);
  assert.equal(withGroupMembers([body.id], map).length, nodes.length);
  assert.equal(withFollowers(withGroupMembers([body.id], map), map).length, nodes.length);
  const [item, ...others] = buildLayerTree(nodes);
  assert.deepEqual([others.length, item.nodeIds.length], [0, nodes.length]);
  assert.deepEqual(
    item.children.filter((part) => !part.locked).map((part) => part.id),
    [button.id]
  );
});

test("an unlocked part is cut off and held by the component's body", () => {
  const { nodes, button, body } = unlocked();
  const hierarchy = buildHierarchy(nodes);
  assert.equal(clipAreas(hierarchy).get(button.id)?.[0].bounds.right, body.x + body.width);
  assert.equal(clipAreas(hierarchy).has(body.id), false);
  const limits = dragLimits([unitOf(button, hierarchy)!]);
  assert.equal(limits.maxX, body.x + body.width - 12 - button.x);
});

test("locking, unlocking and changing the parent keep each other", () => {
  const { button } = unlocked();
  const inFrame = { ...button, groupId: withParent(button, "page") };
  assert.deepEqual(
    [groupOf(inFrame), freedomOf(inFrame), parentRefOf(inFrame)],
    [groupOf(button), "free", "page"]
  );
  const locked = { ...inFrame, groupId: withFreedom(inFrame, undefined) };
  assert.deepEqual([freedomOf(locked), parentRefOf(locked)], [undefined, "page"]);
});

// Biên
test("unlocking the body still drags the whole component", () => {
  const nodes = modal();
  const body = bodyOf(nodes);
  const free = nodes.map((node) => ({ ...node, groupId: withFreedom(node, "free") }));
  assert.equal(withGroupMembers([body.id], byId(free)).length, nodes.length);
  assert.equal(buildLayerTree(free).length, 1);
  assert.equal(withGroupMembers([free.find((n) => n.id !== body.id)!.id], byId(free)).length, 1);
});

test("a part that lies outside the body is not cut off by it", () => {
  const { nodes, button } = unlocked("loose");
  const hierarchy = buildHierarchy(nodes);
  assert.equal(clipAreas(hierarchy).has(button.id), false);
  assert.equal(dragLimits([unitOf(button, hierarchy)!]).maxX, Infinity);
});

test("the common outline is drawn only when the whole component is selected", () => {
  const { nodes, map, button, body } = unlocked();
  assert.equal(selectedGroups([button.id], map).length, 0);
  assert.equal(selectedGroups([body.id], map)[0].length, nodes.length);
});

// Negative
test("a locked part cannot be moved in Layers until it is unlocked", () => {
  const { nodes, button, body } = unlocked();
  const tree = buildLayerTree(nodes);
  const move = { targetId: tree[0].id, position: "before" as const };
  assert.equal(
    planLayerMove(nodes, tree, { itemId: body.id, ...move }),
    LAYER_MOVE_ERRORS.lockedPart
  );
  const plan = planLayerMove(nodes, tree, { itemId: button.id, ...move });
  assert.ok(plan && typeof plan !== "string");
  assert.deepEqual(plan.memberships, [{ id: button.id, groupId: `${button.id}@in:` }]);
});

test("single shapes have no part lock and commands are merged by value", () => {
  const [single] = buildBlockNodes(getBlock("rect")!, { x: 0, y: 0 }, []);
  assert.equal(freedomOf({ ...single, groupId: `${single.id}@free` }), undefined);
  assert.deepEqual(groupCommands([]), []);
  const commands = groupCommands([
    { id: "a", groupId: "g" },
    { id: "b", groupId: "g@free" },
    { id: "c", groupId: "g" },
  ]);
  assert.deepEqual(
    commands.map((command) => (command.type === "Group" ? command.ids : null)),
    [["a", "c"], ["b"]]
  );
});
