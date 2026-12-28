import { test } from "node:test";
import assert from "node:assert/strict";
import type { ShapeNode } from "@fsd/contract";
import { MockAdapter } from "../src/adapters/mockAdapter";

const node = (id: string): ShapeNode => ({
  id,
  kind: "rect",
  x: 0,
  y: 0,
  width: 10,
  height: 10,
  rotation: 0,
  zIndex: 0,
  locked: false,
  visible: true,
  name: id,
  style: {} as ShapeNode["style"],
});

test("CreateShapes adds every node in one delta and one undo step", async () => {
  const adapter = new MockAdapter();
  await adapter.createBoard({
    id: "batch",
    title: "batch",
    createdAt: "",
    updatedAt: "",
    schemaVersion: 1,
    appVersion: "0.1.0",
  });
  const delta = await adapter.dispatchCommandDelta("batch", {
    type: "CreateShapes",
    nodes: [node("a"), node("b"), node("c")],
  });
  assert.equal(delta.added.length, 3);
  await adapter.undoBoard("batch");
  assert.equal((await adapter.openBoard("batch")).nodes.length, 0);
});
