import assert from "node:assert/strict";
import { test } from "node:test";
import {
  buildSnapIndex,
  moveGuides,
  snapMove,
  snapResize,
  thresholdsAt,
} from "../src/lib/canvas/snapping";

const box = (left: number, top: number, width = 100, height = 50) => ({
  left,
  top,
  right: left + width,
  bottom: top + height,
});

test("ngưỡng tính theo pixel màn hình ở mọi mức zoom", () => {
  const index = buildSnapIndex([box(0, 0)]);
  // Lệch 5px thế giới: 100% thì hít (ngưỡng 6), 200% thì không (ngưỡng 3), 50% thì hít (12).
  assert.equal(snapMove(box(5, 300), index, thresholdsAt(1)).dx, -5);
  assert.equal(snapMove(box(5, 300), index, thresholdsAt(2)).dx, 0);
  assert.equal(snapMove(box(10, 300), index, thresholdsAt(0.5)).dx, -10);
});

test("đã hít thì phải ra quá ngưỡng nhả mới thả", () => {
  const index = buildSnapIndex([box(0, 0)]);
  const thresholds = thresholdsAt(1);
  const first = snapMove(box(5, 300), index, thresholds);
  assert.equal(snapMove(box(7, 300), index, thresholds, first.hold).dx, -7);
  assert.equal(snapMove(box(7, 300), index, thresholds).dx, 0);
  assert.equal(snapMove(box(9, 300), index, thresholds, first.hold).dx, 0);
});

test("hai điểm cách đều: tâm thắng cạnh, và hai trục chọn riêng", () => {
  // Tâm khối 1 ở x=150, cạnh trái khối 2 ở x=108: khối kéo (tâm 154, trái 104) cách cả hai 4.
  const index = buildSnapIndex([box(100, 0, 100), box(108, 400, 300)]);
  assert.equal(snapMove(box(104, 200), index, thresholdsAt(1)).dx, -4);
  const vertical = snapMove(box(700, 3), buildSnapIndex([box(0, 0)]), thresholdsAt(1));
  assert.deepEqual([vertical.dx, vertical.dy], [0, -3]);
});

test("cách đều 3 đối tượng: nối tiếp và chen giữa, có nhãn khoảng cách", () => {
  // Hai khối cách nhau 40; khối thứ ba kéo tới gần vị trí cách khối thứ hai đúng 40.
  const row = buildSnapIndex([box(0, 0), box(140, 0)]);
  const after = snapMove(box(283, 10), row, thresholdsAt(1));
  assert.equal(after.dx, -3);
  const gaps = moveGuides(box(280, 10), row).filter((guide) => guide.type === "gap");
  assert.deepEqual(
    gaps.map((guide) => guide.size),
    [40, 40]
  );

  const wide = buildSnapIndex([box(0, 0), box(300, 0)]);
  assert.equal(snapMove(box(153, 10), wide, thresholdsAt(1)).dx, -3); // chen giữa: hở 50 mỗi bên
});

test("tâm và cạnh của frame cha cũng hít được", () => {
  const index = buildSnapIndex([], box(0, 0, 400, 300));
  const result = snapMove(box(153, 127), index, thresholdsAt(1));
  assert.deepEqual([result.dx, result.dy], [-3, -2]);
});

test("đổi cỡ hít theo chiều rộng khối khác", () => {
  const index = buildSnapIndex([box(500, 500, 130, 70)]);
  const result = snapResize(box(0, 0, 127, 50), { x: "right", y: null }, index, thresholdsAt(1));
  assert.equal(result.box.right, 130);
  assert.equal(result.guides.filter((guide) => guide.type === "gap").length, 2);
});

test("1.000 khối: mỗi lần kéo tính dưới một khung hình", () => {
  const many = Array.from({ length: 1000 }, (_, i) => box((i % 40) * 130, Math.floor(i / 40) * 80));
  const index = buildSnapIndex(many);
  const started = performance.now();
  for (let i = 0; i < 100; i++) snapMove(box(1000 + i, 500), index, thresholdsAt(1));
  assert.ok((performance.now() - started) / 100 < 4);
});
