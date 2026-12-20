import test from "node:test";
import assert from "node:assert/strict";
import { validateBoardName } from "../src/lib/home/boardValidation.ts";

test("rejects empty or whitespace-only board name", () => {
  assert.equal(validateBoardName(""), "Tên file không được để trống.");
  assert.equal(validateBoardName("   "), "Tên file không được để trống.");
});

test("rejects board name longer than 100 characters", () => {
  assert.equal(validateBoardName("a".repeat(101)), "Tên file không được vượt quá 100 ký tự.");
  assert.equal(validateBoardName("a".repeat(100)), null);
});

test("rejects forbidden filename characters", () => {
  for (const ch of ["\\", "/", ":", "*", "?", '"', "<", ">", "|"]) {
    assert.equal(validateBoardName(`Wireframe${ch}1`), "Tên file chứa ký tự không được phép.");
  }
});

test("accepts valid Vietnamese board names", () => {
  assert.equal(validateBoardName("Trang đăng nhập v1 (Mobile)"), null);
});
