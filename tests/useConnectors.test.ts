import test from "node:test";
import assert from "node:assert/strict";
import { computed, shallowRef } from "vue";
import type { BoardCommand, ShapeNode } from "@drawteam/contract";
import { useConnectors } from "../src/composables/useConnectors";
import { buildBlockNodes } from "../src/lib/canvas/blocks/build";
import { endPoints, readConnector } from "../src/lib/canvas/connector";
import { getBlock } from "../src/lib/canvas/library";

function setup(wire: ShapeNode) {
  const nodes = shallowRef(new Map<string, ShapeNode>([[wire.id, wire]]));
  const patch = (next: Partial<ShapeNode>) => {
    nodes.value = new Map([[wire.id, { ...nodes.value.get(wire.id)!, ...next }]]);
  };
  const board = {
    nodes,
    sorted: computed(() => [...nodes.value.values()]),
    patchNodes: (patches: Map<string, Partial<ShapeNode>>) => patch(patches.get(wire.id)!),
    dispatch: async (command: BoardCommand) => {
      if (command.type === "UpdateProps") patch(command.patch as Partial<ShapeNode>);
      if (command.type === "CommitTransform") patch(command.transforms[0]);
    },
  };
  const connectors = useConnectors({
    board: board as never,
    selectedIds: { value: [wire.id] },
    ensureCanEdit: () => true,
    notify: assert.fail,
  });
  return { connectors, current: () => nodes.value.get(wire.id)! };
}

test("thả đầu dây vào chỗ trống thì dây ở đúng chỗ thả, mọi kiểu đường", async () => {
  for (const id of ["cdm-link", "link-elbow", "link-curve", "link-poly", "link-loop"]) {
    const [wire] = buildBlockNodes(getBlock(id)!, { x: 0, y: 0 }, []);
    const { connectors, current } = setup(wire);
    connectors.dragEndpoint(wire.id, "to", { x: 500, y: 320 });
    await connectors.dropEndpoint();
    const { x, y, width, rotation } = current();
    const { to } = endPoints({ x, y, length: width, rotation });
    assert.deepEqual([Math.round(to.x), Math.round(to.y)], [500, 320], id);
  }
});

test("kéo đoạn giữa dây vuông góc: lưu độ lệch, hai đầu giữ nguyên, nhấp đúp về giữa", async () => {
  const [wire] = buildBlockNodes(getBlock("link-elbow")!, { x: 0, y: 0 }, []);
  const { connectors, current } = setup(wire);
  const before = endPoints(connectors.geometries.value.get(wire.id)!);
  connectors.dragEndpoint(wire.id, "bend", { x: 130, y: 999 });
  await connectors.dropEndpoint();
  assert.equal(readConnector(current()).bend, 50);
  assert.deepEqual(endPoints(connectors.geometries.value.get(wire.id)!), before);
  await connectors.removeVia(wire.id, "bend");
  assert.equal(readConnector(current()).bend, undefined);
});
