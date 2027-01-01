import test from "node:test";
import assert from "node:assert/strict";
import { SHAPE_KINDS, type BoardDelta, type ShapeNode } from "@fsd/contract";
import { MockAdapter } from "../src/adapters/mockAdapter";
import { createNode } from "../src/lib/canvas/defaults";

test("MockAdapter supports every shape kind and emits BoardDelta on Create/Transform/Update/Delete", async () => {
  const adapter = new MockAdapter();
  const boards = await adapter.listBoards();
  assert.ok(boards.length >= 1);
  const boardId = boards[0].id;

  const deltas: BoardDelta[] = [];
  const unsub = await adapter.subscribeDelta(boardId, (delta) => deltas.push(delta));

  const created: ShapeNode[] = [];
  for (let i = 0; i < SHAPE_KINDS.length; i++) {
    const node = createNode(SHAPE_KINDS[i], { x: i * 40, y: 20 }, created);
    created.push(node);
    await adapter.dispatchCommand(boardId, { type: "CreateShape", node });
  }

  let snap = await adapter.openBoard(boardId);
  assert.equal(snap.nodes.length, SHAPE_KINDS.length);
  assert.deepEqual(
    snap.nodes.map((n) => n.kind),
    [...SHAPE_KINDS]
  );

  // CommitTransform (TC-06)
  const target = snap.nodes[1]; // rect
  await adapter.dispatchCommand(boardId, {
    type: "CommitTransform",
    transforms: [{ id: target.id, x: 100, y: 120, width: 240, height: 48, rotation: 15 }],
  });

  // UpdateProps style + text + locked (TC-06b / TC-07)
  const textNode = snap.nodes[2]; // text
  await adapter.dispatchCommand(boardId, {
    type: "UpdateProps",
    id: textNode.id,
    patch: {
      text: "Tiếng Việt chuẩn",
      style: { fill: "#EFF6FF", fontBold: true, opacity: 0.8 },
    },
  });

  // Group / Ungroup & ReorderLayer (TC-07b / TC-28)
  await adapter.dispatchCommand(boardId, {
    type: "Group",
    ids: [target.id, textNode.id],
    groupId: "grp-1",
  });
  await adapter.dispatchCommand(boardId, {
    type: "ReorderLayer",
    id: target.id,
    zIndex: 6,
  });

  snap = await adapter.openBoard(boardId);
  const updatedRect = snap.nodes.find((n) => n.id === target.id);
  const updatedText = snap.nodes.find((n) => n.id === textNode.id);
  assert.equal(updatedRect?.width, 240);
  assert.equal(updatedRect?.height, 48);
  assert.equal(updatedRect?.rotation, 15);
  assert.equal(updatedRect?.groupId, "grp-1");
  assert.equal(updatedRect?.zIndex, 6);
  assert.equal(updatedText?.text, "Tiếng Việt chuẩn");
  assert.equal(updatedText?.style.fontBold, true);
  assert.equal(updatedText?.style.opacity, 0.8);

  // DeleteShapes (TC-07)
  await adapter.dispatchCommand(boardId, { type: "DeleteShapes", ids: [target.id] });
  snap = await adapter.openBoard(boardId);
  assert.equal(snap.nodes.length, SHAPE_KINDS.length - 1);
  assert.equal(
    snap.nodes.some((n) => n.id === target.id),
    false
  );

  // Undo & Redo restores deleted shape (TC-29)
  const undoRes = await adapter.undoBoard(boardId);
  assert.equal(undoRes.applied, true);
  assert.equal(
    undoRes.snapshot.nodes.some((n) => n.id === target.id),
    true
  );

  const redoRes = await adapter.redoBoard(boardId);
  assert.equal(redoRes.applied, true);
  assert.equal(
    redoRes.snapshot.nodes.some((n) => n.id === target.id),
    false
  );

  // Delta assertions
  assert.ok(deltas.some((d) => d.added.length === 1));
  assert.ok(deltas.some((d) => d.updated.length >= 1));
  assert.ok(deltas.some((d) => d.removedIds.includes(target.id)));

  unsub();
});

test("MockAdapter.renameBoard rejects forbidden characters and duplicate board names", async () => {
  const adapter = new MockAdapter();
  const [first] = await adapter.listBoards();
  const now = new Date().toISOString();
  await adapter.createBoard({
    id: "board-2",
    title: "Trang chủ",
    schemaVersion: 1,
    appVersion: "0.1.0",
    createdAt: now,
    updatedAt: now,
  });

  await assert.rejects(
    () => adapter.renameBoard(first.id, "Bad/Name*"),
    /Tên file không được chứa ký tự đặc biệt\./
  );
  await assert.rejects(
    () => adapter.renameBoard(first.id, "trang chủ"),
    /Tên file "trang chủ\.fsd" đã tồn tại\./
  );
  const renamed = await adapter.renameBoard(first.id, "Màn hình mới");
  assert.equal(renamed.title, "Màn hình mới");
});
