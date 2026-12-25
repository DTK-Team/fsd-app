import test from "node:test";
import assert from "node:assert/strict";
import type { ShapeKind, ShapeNode } from "@drawteam/contract";
import { createNode } from "../src/lib/canvas/defaults";
import { parseNavbarText, replaceNavbarField } from "../src/lib/canvas/navbar";
import { canEditText, readField, resolveTextEdit } from "../src/lib/canvas/textEdit";

// Chạy: npx esbuild tests/textEdit.test.ts --bundle --platform=node --format=esm | node --input-type=module
const make = (kind: ShapeKind, patch: Partial<ShapeNode> = {}): ShapeNode => ({
  ...createNode(kind, { x: 0, y: 0 }, []),
  ...patch,
});
const TOO_LONG = "Nội dung không được vượt quá 200 ký tự.";

// Happy path
test("editing a text block saves the new text in NFC", () => {
  const result = resolveTextEdit(make("text"), 0, "Đăng nhập hệ thống".normalize("NFD"));
  assert.deepEqual(result, { type: "save", text: "Đăng nhập hệ thống".normalize("NFC") });
});

test("each navbar label is read and replaced on its own", () => {
  const navbar = make("navbar");
  assert.deepEqual(
    [0, 1, 5].map((i) => readField(navbar, i)),
    ["Brand", "Product", "Sign up"]
  );
  assert.deepEqual(resolveTextEdit(navbar, 1, "Sản phẩm"), {
    type: "save",
    text: "Brand\nSản phẩm\nPricing\nDocs\nAbout\nSign up",
  });
});

test("only text blocks accept line breaks", () => {
  assert.deepEqual(resolveTextEdit(make("text"), 0, "a\nb"), { type: "save", text: "a\nb" });
  assert.deepEqual(resolveTextEdit(make("button"), 0, "a\nb"), { type: "save", text: "a b" });
});

// Biên
test("200 characters are accepted, 201 are rejected", () => {
  assert.equal(resolveTextEdit(make("text"), 0, "a".repeat(200)).type, "save");
  assert.deepEqual(resolveTextEdit(make("text"), 0, "a".repeat(201)), {
    type: "invalid",
    message: TOO_LONG,
  });
});

test("empty text is allowed only where the block stays clickable", () => {
  assert.equal(resolveTextEdit(make("text"), 0, "  ").type, "unchanged");
  assert.deepEqual(resolveTextEdit(make("button"), 0, ""), { type: "save", text: "" });
  assert.equal(resolveTextEdit(make("button", { groupId: "g" }), 0, "").type, "unchanged");
});

test("navbar keeps the short form while only the brand changes", () => {
  assert.equal(replaceNavbarField("Brand", 0, "FSD"), "FSD");
  const edited = replaceNavbarField("Brand", 5, "Đăng ký");
  assert.equal(replaceNavbarField(edited, 5, "Sign up"), "Brand");
  assert.deepEqual(parseNavbarText("A\nB"), ["A", "B"]);
});

// Negative
test("unchanged text and unknown navbar fields never produce a command", () => {
  assert.equal(resolveTextEdit(make("button"), 0, "Button").type, "unchanged");
  assert.equal(replaceNavbarField("Brand", 9, "x"), "Brand");
  assert.equal(replaceNavbarField("Brand", -1, "x"), "Brand");
});

test("blocks without text, icons and blank component parts cannot be edited", () => {
  for (const kind of ["frame", "rect", "image"] as const)
    assert.equal(canEditText(make(kind)), false);
  assert.equal(canEditText(undefined), false);
  assert.equal(canEditText(make("button", { groupId: "g", text: "" })), false);
  const icon = make("text");
  icon.style.fontFamily = "DrawTeam Icons";
  assert.equal(canEditText(icon), false);
});
