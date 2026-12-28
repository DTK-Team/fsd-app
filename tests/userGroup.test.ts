import assert from "node:assert/strict";
import { test } from "node:test";
import type { ShapeNode } from "@fsd/contract";
import { indexByRef, readConnector, writeConnector } from "../src/lib/canvas/connector";
import {
  GROUP_FRAME_MESSAGE,
  GROUP_LOCKED_MESSAGE,
  planGroup,
  planUngroup,
  type GroupPlan,
} from "../src/lib/canvas/userGroup";

const node = (id: string, patch: Partial<ShapeNode> = {}): ShapeNode => ({
  id,
  kind: "rect",
  x: 0,
  y: 0,
  width: 100,
  height: 50,
  rotation: 0,
  zIndex: 0,
  locked: false,
  visible: true,
  style: {},
  text: "",
  groupId: null,
  ...patch,
});
const map = (...nodes: ShapeNode[]) => new Map(nodes.map((item) => [item.id, item]));
const wire = (ref: string) =>
  writeConnector({
    from: { ref, cap: "none", label: "" },
    to: { ref: null, cap: "none", label: "" },
    label: "",
  });

test("gom ba khối thành một nhóm, tách ra lại thành ba khối độc lập", () => {
  const nodes = map(node("a"), node("b", { x: 200 }), node("c", { x: 400 }));
  const plan = planGroup(["a", "b", "c"], nodes, "g") as GroupPlan;
  assert.deepEqual(
    plan.memberships,
    ["a", "b", "c"].map((id) => ({ id, groupId: "g" }))
  );

  const grouped = map(...[...nodes.values()].map((item) => ({ ...item, groupId: "g" })));
  const undo = planUngroup(["a"], grouped) as GroupPlan;
  assert.deepEqual(undo.ungroup, ["g"]);
  assert.deepEqual(undo.memberships, []);
});

test("không gom frame hay khối đang khóa", () => {
  const frame = map(node("f", { kind: "frame" }), node("a", { x: 500 }));
  assert.equal(planGroup(["f", "a"], frame, "g"), GROUP_FRAME_MESSAGE);
  const locked = map(node("a", { locked: true }), node("b", { x: 200 }));
  assert.equal(planGroup(["a", "b"], locked, "g"), GROUP_LOCKED_MESSAGE);
});

test("dây bám vào khối đơn vẫn bám khi gom; bám vào nhóm thì chuyển sang khối nền khi tách", () => {
  const single = map(node("a"), node("b"), node("w", { text: wire("a") }));
  assert.deepEqual((planGroup(["a", "b"], single, "g") as GroupPlan).texts, []);
  const grouped = map(node("a", { groupId: "g" }), node("b", { groupId: "g" }));
  assert.equal(indexByRef(grouped.values()).get("a")?.[0].id, "a");

  const attached = map(
    node("big", { groupId: "g", width: 300 }),
    node("small", { groupId: "g" }),
    node("w", { text: wire("g") })
  );
  const [change] = (planUngroup(["big"], attached) as GroupPlan).texts;
  assert.equal(readConnector(node("w", { text: change.text })).from.ref, "big");
});
