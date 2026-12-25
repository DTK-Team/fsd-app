import test from "node:test";
import assert from "node:assert/strict";
import type { BoardDelta } from "@drawteam/contract";
import { MockAdapter } from "../src/adapters/mockAdapter";
import { createNode } from "../src/lib/canvas/defaults";
import {
  createMarker,
  createSheetView,
  MAIN_SHEET_ID,
  nextTitle,
  orderChanges,
  readSheets,
  sheetNodeIds,
  sheetOf,
  validateSheetTitle,
} from "../src/lib/canvas/sheets";

// Chạy: npx esbuild tests/sheets.test.ts --bundle --platform=node --format=esm | node --input-type=module
const rect = () => createNode("rect", { x: 0, y: 0 }, []);

async function boardWithTwoSheets() {
  const adapter = new MockAdapter();
  const [{ id }] = await adapter.listBoards();
  const main = createSheetView(adapter, MAIN_SHEET_ID);
  const second = createSheetView(adapter, "s2");
  return { adapter, id, main, second };
}

// Happy path
test("each sheet only sees and changes its own shapes", async () => {
  const { adapter, id, main, second } = await boardWithTwoSheets();
  const before = (await main.openBoard(id)).nodes.length;
  const [a, b] = [rect(), rect()];
  await main.dispatchCommand(id, { type: "CreateShape", node: a });
  const returned = await second.dispatchCommand(id, { type: "CreateShape", node: b });
  assert.deepEqual(
    returned.nodes.map((node) => node.id),
    [b.id]
  );
  await second.dispatchCommand(id, { type: "UpdateProps", id: b.id, patch: { name: "B" } });
  await second.dispatchCommand(id, { type: "Group", ids: [b.id], groupId: "g" });
  await second.dispatchCommand(id, { type: "ReorderLayer", id: b.id, zIndex: 7 });
  const [node] = (await second.openBoard(id)).nodes;
  assert.deepEqual([node.id, node.name, node.groupId, node.zIndex], [b.id, "B", "g", 7]);
  assert.equal((await main.openBoard(id)).nodes.length, before + 1);
  assert.equal((await adapter.openBoard(id)).nodes.length, before + 2);
  await second.dispatchCommand(id, { type: "DeleteShapes", ids: [b.id] });
  assert.equal((await second.openBoard(id)).nodes.length, 0);
});

test("deltas reach only the sheet they belong to", async () => {
  const { id, main, second } = await boardWithTwoSheets();
  const seen: BoardDelta[] = [];
  await main.subscribeDelta(id, (delta) => seen.push(delta));
  await second.dispatchCommand(id, { type: "CreateShape", node: rect() });
  assert.deepEqual(seen[0].added, []);
});

test("sheets are listed by order with their names", () => {
  const markers = [createMarker("b", "Hai", 1), createMarker(MAIN_SHEET_ID, "Một", 0)];
  assert.deepEqual(
    readSheets(markers, []).map((sheet) => sheet.title),
    ["Một", "Hai"]
  );
  const byId = new Map(markers.map((marker) => [marker.id, marker]));
  assert.deepEqual(orderChanges(["b", MAIN_SHEET_ID], byId), [
    { id: "@sheet:b", zIndex: 0 },
    { id: "@sheet:main", zIndex: 1 },
  ]);
  assert.deepEqual(orderChanges([MAIN_SHEET_ID, "b"], byId), []);
});

// Biên
test("old files and empty boards show one sheet, orphaned shapes stay reachable", () => {
  assert.deepEqual(readSheets([], ["x"]), [
    { id: MAIN_SHEET_ID, title: "Sheet 1", hasMarker: false },
  ]);
  assert.equal(readSheets([], []).length, 1);
  const second = createMarker("b", "Sheet 1", 0);
  assert.equal(readSheets([second], ["@s:b:x"]).length, 1); // sheet đầu đã bị xóa
  assert.deepEqual(
    readSheets([second], ["x"]).map((sheet) => sheet.title),
    ["Sheet 2", "Sheet 1"]
  );
});

test("ids map back to their sheet and new names skip used ones", () => {
  assert.deepEqual(["x", "@s:b:x:y", "@sheet:b"].map(sheetOf), [MAIN_SHEET_ID, "b", null]);
  assert.deepEqual(sheetNodeIds("b", ["x", "@s:b:1", "@s:bb:1", "@sheet:b"]), ["@s:b:1"]);
  assert.equal(nextTitle([{ title: "sheet 1" }, { title: "Sheet 3" }]), "Sheet 2");
});

// Negative
test("bad names are refused", () => {
  assert.equal(validateSheetTitle("  ", []), "Tên sheet không được để trống.");
  assert.equal(validateSheetTitle("SHEET 1 ", [{ title: "Sheet 1" }]), "Đã có sheet cùng tên.");
  assert.match(validateSheetTitle("a".repeat(32), []) ?? "", /31 ký tự/);
  assert.equal(validateSheetTitle("a".repeat(31), []), null);
});

test("a sheet cannot touch another sheet, and failures are passed on", async () => {
  const { id, main, second } = await boardWithTwoSheets();
  const node = rect();
  await main.dispatchCommand(id, { type: "CreateShape", node });
  await second.dispatchCommand(id, { type: "DeleteShapes", ids: [node.id] });
  assert.ok((await main.openBoard(id)).nodes.some((item) => item.id === node.id));
  await assert.rejects(second.openBoard("khong-co"));
  assert.equal(second.mode, "mock");
  assert.equal((await second.listBoards()).length, 1);
});
