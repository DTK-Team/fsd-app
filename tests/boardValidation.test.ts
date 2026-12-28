import test from "node:test";
import assert from "node:assert/strict";
import { validateBoardName } from "../src/lib/home/boardValidation.ts";

test("rejects empty or whitespace-only board name", () => {
  assert.equal(validateBoardName(""), "Tên file không được để trống.");
  assert.equal(validateBoardName("   "), "Tên file không được để trống.");
  assert.equal(validateBoardName("  .fsd  "), "Tên file không được để trống.");
});

test("rejects board name longer than 100 characters", () => {
  assert.equal(validateBoardName("a".repeat(101)), "Tên file không được vượt quá 100 ký tự.");
  assert.equal(validateBoardName("a".repeat(100)), null);
});

test("rejects forbidden filename characters, control chars, trailing dots, and reserved names", () => {
  for (const ch of ["\\", "/", ":", "*", "?", '"', "<", ">", "|", "\0", "\n"]) {
    assert.equal(validateBoardName(`Wireframe${ch}1`), "Tên file không được chứa ký tự đặc biệt.");
  }
  for (const bad of [".", "..", "Trang chủ.", "CON", "nul", "COM1", "lpt9.txt"]) {
    assert.equal(validateBoardName(bad), "Tên file không được chứa ký tự đặc biệt.");
  }
});

test("rejects duplicate board names case-insensitively with or without .fsd suffix", () => {
  const existing = ["Trang chủ.fsd", "Dashboard"];
  assert.equal(validateBoardName("trang chủ", existing), 'Tên file "trang chủ.fsd" đã tồn tại.');
  assert.equal(
    validateBoardName("DASHBOARD.fsd", existing),
    'Tên file "DASHBOARD.fsd" đã tồn tại.'
  );
  assert.equal(validateBoardName("Trang đăng nhập", existing), null);
});

test("accepts valid Vietnamese board names", () => {
  assert.equal(validateBoardName("Trang đăng nhập v1 (Mobile)"), null);
});
