import test from "node:test";
import assert from "node:assert/strict";
import {
  assignSlot,
  parseSlots,
  QUICK_SLOT_MAX,
  quickKeyLabel,
  slotForKey,
} from "../src/lib/canvas/quickBar";

// Chạy: npx esbuild tests/quickBar.test.ts --bundle --platform=node --format=esm | node --input-type=module
const TEN = Array.from({ length: QUICK_SLOT_MAX }, (_, i) => `b${i}`);
const any = () => true;

// Happy path
test("slots answer to 1, 2, … 9, 0 from top to bottom", () => {
  assert.deepEqual(
    TEN.map((_, i) => quickKeyLabel(i)),
    ["1", "2", "3", "4", "5", "6", "7", "8", "9", "0"]
  );
  TEN.forEach((_, i) => assert.equal(slotForKey(`Digit${quickKeyLabel(i)}`), i));
  assert.equal(slotForKey("Numpad3"), 2);
});

test("blocks can be added, replaced and swapped", () => {
  assert.deepEqual(assignSlot(["a"], null, "b"), ["a", "b"]);
  assert.deepEqual(assignSlot(["a", "b"], 0, "c"), ["c", "b"]);
  assert.deepEqual(assignSlot(["a", "b", "c"], 0, "c"), ["c", "b", "a"]);
});

// Biên
test("a full bar takes no more blocks but its slots can still change", () => {
  assert.equal(assignSlot(TEN, null, "new"), TEN);
  assert.equal(assignSlot(TEN, 9, "new")[9], "new");
  assert.equal(assignSlot(TEN, 9, "new").length, QUICK_SLOT_MAX);
});

test("saved lists are cut to ten and cleaned of duplicates and unknown blocks", () => {
  assert.equal(parseSlots(JSON.stringify([...TEN, "extra"]), any).length, QUICK_SLOT_MAX);
  assert.deepEqual(
    parseSlots('["a","a","gone","b"]', (id) => id !== "gone"),
    ["a", "b"]
  );
});

// Negative
test("nothing changes for a block already there or a slot that does not exist", () => {
  const slots = ["a", "b"];
  assert.equal(assignSlot(slots, null, "a"), slots);
  assert.equal(assignSlot(slots, 1, "b"), slots);
  for (const index of [-1, 2, 99]) assert.equal(assignSlot(slots, index, "c"), slots);
});

test("broken storage and other keys are ignored", () => {
  for (const raw of [null, "", "{", "5", "null", '{"a":1}', "[1,null]"]) {
    assert.deepEqual(parseSlots(raw, any), []);
  }
  for (const code of ["KeyA", "Digit", "Digit12", "NumpadAdd", ""]) {
    assert.equal(slotForKey(code), null);
  }
});
