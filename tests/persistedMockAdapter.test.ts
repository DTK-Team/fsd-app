import test from "node:test";
import assert from "node:assert/strict";
import { CURRENT_SCHEMA_VERSION } from "@drawteam/contract";
import { createNode } from "../src/lib/canvas/defaults";
import { PersistedMockAdapter } from "../src/lib/canvas/persistedMockAdapter";

// Chạy: npx esbuild tests/persistedMockAdapter.test.ts --bundle --platform=node --format=esm | node --input-type=module
const store = new Map<string, string>();
Object.defineProperty(globalThis, "localStorage", {
  configurable: true,
  value: {
    getItem: (key: string) => store.get(key) ?? null,
    setItem: (key: string, value: string) => void store.set(key, value),
    removeItem: (key: string) => void store.delete(key),
  },
});

async function boardWithOneShape() {
  store.clear();
  const adapter = new PersistedMockAdapter();
  const id = "board-1";
  const now = new Date().toISOString();
  await adapter.createBoard({
    id,
    title: "Board 1",
    schemaVersion: CURRENT_SCHEMA_VERSION,
    appVersion: "0.1.0",
    createdAt: now,
    updatedAt: now,
  });
  const node = createNode("rect", { x: 0, y: 0 }, []);
  await adapter.dispatchCommand(id, { type: "CreateShape", node });
  return id;
}

// Happy path
test("shapes survive reopening the board after a reload, more than once", async () => {
  const id = await boardWithOneShape();
  for (let reload = 0; reload < 3; reload += 1) {
    const adapter = new PersistedMockAdapter();
    assert.equal((await adapter.openBoard(id)).nodes.length, 1);
    const { snapshot, role } = await adapter.openFsdArchive(`${id}.fsd`);
    assert.deepEqual([snapshot.nodes.length, role], [1, "can_edit"]);
    assert.equal((await adapter.openBoard(id)).nodes.length, 1);
  }
});

// Biên
test("the file name is matched through folders and upper-case extensions", async () => {
  const id = await boardWithOneShape();
  const adapter = new PersistedMockAdapter();
  assert.equal((await adapter.openFsdArchive(`C:\\boards\\${id}.FSD`)).snapshot.nodes.length, 1);
});

test("a board that does not exist yet is still created empty", async () => {
  await boardWithOneShape();
  const { snapshot } = await new PersistedMockAdapter().openFsdArchive("moi.fsd");
  assert.deepEqual([snapshot.meta.id, snapshot.nodes.length], ["moi", 0]);
});

// Negative
test("a wrong file type is rejected and leaves the saved board alone", async () => {
  const id = await boardWithOneShape();
  await assert.rejects(new PersistedMockAdapter().openFsdArchive(`${id}.zip`));
  assert.equal((await new PersistedMockAdapter().openBoard(id)).nodes.length, 1);
});
