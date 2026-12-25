import test from "node:test";
import assert from "node:assert/strict";
import { clampView, scrollRange, thumbOf, viewAtThumb, wheelDelta } from "../src/lib/canvas/scroll";

// Chạy: npx esbuild tests/scroll.test.ts --bundle --platform=node --format=esm | node --input-type=module
const page = { width: 1000, height: 600 };
const wheel = (part: object) => ({ deltaX: 0, deltaY: 0, deltaMode: 0, shiftKey: false, ...part });

// Happy path
test("the wheel scrolls vertically, Shift turns it sideways", () => {
  assert.deepEqual(wheelDelta(wheel({ deltaY: 100 }), page), { x: 0, y: 100 });
  assert.deepEqual(wheelDelta(wheel({ deltaY: 100, shiftKey: true }), page), { x: 100, y: 0 });
  assert.deepEqual(wheelDelta(wheel({ deltaX: 30, deltaY: 5 }), page), { x: 30, y: 5 });
});

test("dragging the thumb and reading it back give the same view", () => {
  const range = scrollRange({ contentStart: 0, contentEnd: 2000, view: 300, viewSize: 600 });
  const thumb = thumbOf(300, 600, range, 588);
  assert.ok(thumb.offset > 0 && thumb.offset + thumb.size < 588);
  assert.ok(Math.abs(viewAtThumb(thumb.offset, thumb.size, 600, range, 588) - 300) < 1e-6);
});

// Biên
test("scrolling stops while a strip of the content is still visible", () => {
  const range = scrollRange({ contentStart: 0, contentEnd: 500, view: 0, viewSize: 600 });
  assert.equal(clampView(1e9, 600, range), 420);
  assert.equal(clampView(-1e9, 600, range), -520);
});

test("a view panned far away stays inside the range", () => {
  const range = scrollRange({ contentStart: 0, contentEnd: 500, view: 90000, viewSize: 600 });
  assert.equal(clampView(90000, 600, range), 90000);
  const { offset, size } = thumbOf(90000, 600, range, 588);
  assert.equal(size, 32);
  assert.equal(offset + size, 588);
});

test("wheels that report lines or pages are converted to pixels", () => {
  assert.equal(wheelDelta(wheel({ deltaY: 3, deltaMode: 1 }), page).y, 120);
  assert.equal(wheelDelta(wheel({ deltaY: 1, deltaMode: 2 }), page).y, 600);
});

// Negative
test("no room to scroll never yields NaN or a negative size", () => {
  const range = { min: 0, max: 600 };
  assert.deepEqual(thumbOf(0, 600, range, 588), { offset: 0, size: 588 });
  assert.deepEqual(thumbOf(0, 0, { min: 0, max: 0 }, -12), { offset: 0, size: 0 });
  assert.equal(viewAtThumb(50, 588, 600, range, 588), 0);
});
