import assert from "node:assert/strict";
import test from "node:test";
import { nextTick, ref, shallowRef } from "vue";
import type { ShapeNode } from "@fsd/contract";
import { MockAdapter } from "../src/adapters/mockAdapter";
import { useFrameScope } from "../src/composables/useFrameScope";
import { createNode, zIndexBelow } from "../src/lib/canvas/defaults";

const frame = createNode("frame", { x: 0, y: 0 }, []);

test("đổi cỡ kèm kiểu khung: Hoàn tác một lần là về đúng frame chờ chọn", async () => {
  const adapter = new MockAdapter();
  const { id: boardId } = (await adapter.createBoard({ title: "undo" } as never)).meta;
  const pending = { ...frame, text: "device:pick" };
  await adapter.dispatchCommand(boardId, { type: "CreateShapes", nodes: [pending] });
  const { id, x, y, rotation } = pending;
  await adapter.dispatchCommand(boardId, {
    type: "CommitTransform",
    transforms: [{ id, x, y, width: 390, height: 844, rotation, text: "device:phone" }],
  });
  assert.equal((await adapter.openBoard(boardId)).nodes[0].text, "device:phone");

  await adapter.undoBoard(boardId);

  const [node] = (await adapter.openBoard(boardId)).nodes;
  assert.deepEqual(
    [node.width, node.height, node.text],
    [pending.width, pending.height, "device:pick"]
  );
});

test("frame đang ở trong bị xóa thì ra ngoài", async () => {
  const nodes = shallowRef(new Map<string, ShapeNode>([[frame.id, frame]]));
  const scope = useFrameScope(() => nodes.value, ref<string[]>([]));
  scope.entered.value = frame.id;

  nodes.value = new Map();
  await nextTick();

  assert.equal(scope.entered.value, null);
});

test("khung chờ nằm dưới mọi khối, kể cả khi bảng trống hay đã có lớp âm", () => {
  assert.equal(zIndexBelow([]), 0);
  assert.equal(zIndexBelow([{ ...frame, zIndex: 5 }]), 0);
  assert.equal(zIndexBelow([{ ...frame, zIndex: -3 }]), -4);
});
