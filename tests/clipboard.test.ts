import test from "node:test";
import assert from "node:assert/strict";
import { shallowRef } from "vue";
import type { BoardCommand, ShapeNode } from "@fsd/contract";
import { useClipboard } from "../src/composables/useClipboard";
import { buildBlockNodes } from "../src/lib/canvas/blocks/build";
import { getBlock } from "../src/lib/canvas/library";
import { createNode } from "../src/lib/canvas/defaults";
import { buildHierarchy, unitOf } from "../src/lib/canvas/hierarchy";

function setup() {
  const make = (id: string, kind: "frame" | "rect", x: number, zIndex: number): ShapeNode => ({
    ...createNode(kind, { x, y: 0 }, []),
    id,
    x,
    y: 0,
    width: kind === "frame" ? 400 : 100,
    height: kind === "frame" ? 300 : 50,
    zIndex,
    groupId: null,
  });
  const a = make("a", "frame", 0, 0);
  const b = make("b", "frame", 1000, 1);
  const rect = { ...make("r", "rect", 40, 2), y: 60, groupId: "r@in:a" };
  const nodes = shallowRef(new Map([a, b, rect].map((node) => [node.id, node])));
  const ids = shallowRef<string[]>([]);
  const board = {
    nodes,
    dispatch: async (command: BoardCommand) => {
      if (command.type !== "CreateShapes") return;
      nodes.value = new Map([...nodes.value, ...command.nodes.map((n) => [n.id, n] as const)]);
    },
  };
  const selection = { ids, select: (next: string[]) => (ids.value = next) };
  const clipboard = useClipboard(board as never, selection as never, () => true);
  const pasted = () => nodes.value.get(ids.value[0])!;
  const parentOf = (node: ShapeNode) =>
    unitOf(node, buildHierarchy(nodes.value.values()))?.parent?.ref;
  return { ids, clipboard, pasted, parentOf, nodes };
}

test("dán khi đang chọn frame khác: khối chuyển sang frame đó, giữ vị trí tương đối", async () => {
  const { ids, clipboard, pasted, parentOf } = setup();
  ids.value = ["r"];
  clipboard.copy();
  ids.value = ["b"];
  await clipboard.paste();
  assert.equal(parentOf(pasted()), "b");
  assert.deepEqual([pasted().x, pasted().y], [1040, 60]);
});

test("dán khi không chọn frame: vẫn lệch cạnh bản gốc trong frame cũ", async () => {
  const { ids, clipboard, pasted, parentOf } = setup();
  ids.value = ["r"];
  clipboard.copy();
  await clipboard.paste();
  assert.equal(parentOf(pasted()), "a");
  assert.ok(pasted().x > 40 && pasted().x < 400);
});

test("nhân bản frame chép luôn khối bên trong, bản sao nằm trong frame mới", async () => {
  const { ids, clipboard, pasted, parentOf, nodes } = setup();
  ids.value = ["a"];
  await clipboard.duplicate();
  assert.equal(nodes.value.size, 5);
  assert.deepEqual(ids.value, [pasted().id]);
  const inner = [...nodes.value.values()].find((n) => n.kind === "rect" && n.id !== "r")!;
  assert.equal(parentOf(inner), pasted().id);
  assert.deepEqual([inner.x - pasted().x, inner.y - pasted().y], [40, 60]);
});

test("dán tác nhân khi đang chọn khung hệ thống: không lọt vào trong khung", async () => {
  const { ids, clipboard, pasted, nodes } = setup();
  const [actor] = buildBlockNodes(getBlock("uc-actor")!, { x: 1600, y: 0 }, []);
  const actors = buildBlockNodes(getBlock("uc-actor")!, { x: 1600, y: 0 }, []);
  const boundary = buildBlockNodes(getBlock("uc-boundary")!, { x: 0, y: 600 }, [actor]);
  nodes.value = new Map([...actors, ...boundary].map((node) => [node.id, node]));
  ids.value = actors.map((node) => node.id);
  clipboard.copy();
  ids.value = boundary.map((node) => node.id);
  await clipboard.paste();
  const frame = boundary.find((node) => node.kind === "frame")!;
  const copy = pasted();
  assert.ok(
    copy.x > frame.x + frame.width || copy.y + copy.height < frame.y,
    `tác nhân bị dán vào (${copy.x}, ${copy.y})`
  );
});
