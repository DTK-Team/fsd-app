import test from "node:test";
import assert from "node:assert/strict";
import { shallowRef } from "vue";
import type { ShapeNode } from "@fsd/contract";
import { buildBlockNodes } from "../src/lib/canvas/blocks/build";
import { getBlock } from "../src/lib/canvas/library";
import { HELD_MESSAGE, useGrouping } from "../src/composables/useGrouping";
import type { Board } from "../src/composables/useBoard";
import type { Selection } from "../src/composables/useSelection";

test("lock and ungroup leave a part that someone else is holding", async () => {
  const parts = buildBlockNodes(getBlock("card")!, { x: 0, y: 0 }, []);
  const nodes = shallowRef(new Map<string, ShapeNode>(parts.map((node) => [node.id, node])));
  const held = parts[1].id;
  const sent: unknown[] = [];
  const messages: string[] = [];
  const grouping = useGrouping({
    board: {
      nodes,
      patchNodes: () => assert.fail("không được sửa khối"),
      dispatch: async (command: unknown) => void sent.push(command),
    } as unknown as Board,
    selection: { ids: shallowRef(parts.map((node) => node.id)) } as unknown as Selection,
    ensureCanEdit: () => true,
    notify: (message) => messages.push(message),
    isHeld: (id) => id === held,
  });

  await grouping.toggleLock();
  await grouping.ungroup();

  assert.deepEqual(sent, []);
  assert.deepEqual(messages, [HELD_MESSAGE, HELD_MESSAGE]);
});
