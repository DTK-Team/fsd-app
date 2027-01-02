import { test } from "node:test";
import assert from "node:assert/strict";
import type { ShapeNode } from "@fsd/contract";
import { blockExtent, buildBlockNodes } from "../src/lib/canvas/blocks/build";
import { createNode } from "../src/lib/canvas/defaults";
import { nodeBounds, type Bounds } from "../src/lib/canvas/frame";
import { actorSpot, addsFrameOverlap } from "../src/lib/canvas/frameRules";
import { resizeParts } from "../src/lib/canvas/group";
import { buildHierarchy, unitOf } from "../src/lib/canvas/hierarchy";
import { getBlock } from "../src/lib/canvas/library";
import { computeReorder } from "../src/lib/canvas/zorder";

const block = (id: string, x: number, y: number) => buildBlockNodes(getBlock(id)!, { x, y }, []);
const map = <T extends { id: string }>(nodes: T[]) => new Map(nodes.map((n) => [n.id, n]));

test("đẩy xuống dưới cùng: frame chứa khối vẫn nằm dưới khối đó", () => {
  const at = (id: string, zIndex: number) => ({
    ...createNode("rect", { x: 0, y: 0 }, []),
    id,
    zIndex,
  });
  const nodes = [at("other", 0), at("frame", 1), at("a", 2), at("b", 3)];
  const changes = computeReorder(nodes, ["b"], "back", () => ["frame"]);
  const z = new Map(nodes.map((n) => [n.id, n.zIndex]));
  for (const change of changes) z.set(change.id, change.zIndex);
  assert.deepEqual(
    [...z].sort((a, b) => a[1] - b[1]).map(([id]) => id),
    ["other", "frame", "b", "a"]
  );
  assert.ok(!changes.some((change) => change.id === "frame" || change.id === "other"));
});

test("đẩy nhiều khối xuống dưới cùng: giữ thứ tự với nhau, frame đứng yên", () => {
  const at = (id: string, zIndex: number) => ({
    ...createNode("rect", { x: 0, y: 0 }, []),
    id,
    zIndex,
  });
  const nodes = [at("other", 0), at("frame", 1), at("a", 2), at("b", 3), at("c", 4)];
  const changes = computeReorder(nodes, ["b", "c"], "back", () => ["frame"]);
  const z = new Map(nodes.map((n) => [n.id, n.zIndex]));
  for (const change of changes) z.set(change.id, change.zIndex);
  assert.deepEqual(
    [...z].sort((a, b) => a[1] - b[1]).map(([id]) => id),
    ["other", "frame", "b", "c", "a"]
  );
});

test("khung hệ thống được đè frame khác", () => {
  const first = block("uc-boundary", 0, 0);
  const second = block("uc-boundary", 1000, 0);
  const frame = second.find((n) => n.kind === "frame")!;
  const moved = { id: frame.id, x: 0, y: 0, width: 360, height: 400, rotation: 0 };
  assert.equal(addsFrameOverlap(map([...first, ...second]), [moved]), false);
});

test("khung hệ thống không tự nhận tác nhân, vẫn nhận use case", () => {
  const system = block("uc-boundary", 0, 0);
  const actor = block("uc-actor", 40, 100).map((n) => ({ ...n, zIndex: n.zIndex + 10 }));
  const useCase = block("uc-use-case", 160, 100).map((n) => ({ ...n, zIndex: n.zIndex + 20 }));
  const hierarchy = buildHierarchy([...system, ...actor, ...useCase]);
  assert.equal(unitOf(actor[0], hierarchy)!.parent, null);
  assert.ok(unitOf(useCase[0], hierarchy)!.parent);
});

test("kéo góc thẻ: cỡ chữ phóng theo", () => {
  const card = block("card", 0, 0);
  const from = { left: 0, top: 0, width: 300, height: 260 };
  const { fonts } = resizeParts(card, from, { ...from, width: 600, height: 520 });
  assert.ok(fonts.size > 0);
  for (const node of card) {
    const size = fonts.get(node.id);
    if (size !== undefined) assert.equal(size, node.style.fontSize * 2);
  }
});

test("kéo cạnh thẻ: chữ giữ cỡ và chiều cao, ảnh nhận phần dư", () => {
  const card = block("card", 0, 0);
  const right = Math.max(...card.map((n) => n.x + n.width));
  const bottom = Math.max(...card.map((n) => n.y + n.height));
  const from = { left: 0, top: 0, width: right, height: bottom };
  const { transforms, fonts } = resizeParts(card, from, { ...from, height: bottom + 200 });
  assert.equal(fonts.size, 0);
  const wider = resizeParts(card, from, { ...from, width: right * 2 });
  assert.equal(wider.fonts.size, 0);
  const next = map(transforms);
  for (const node of card) {
    const after = next.get(node.id)!;
    if (node.kind === "text") assert.equal(after.height, node.height);
    if (node.kind === "image") assert.equal(after.height, node.height + 200);
  }
});

test("tác nhân không đặt vào khung hệ thống và không đè tác nhân khác", () => {
  const boundary = buildBlockNodes(getBlock("uc-boundary")!, { x: 0, y: 0 }, []);
  const preset = getBlock("uc-actor")!;
  const extent = blockExtent(preset);
  const frame = boundary.find((node) => node.kind === "frame")!;
  const apart = (a: Bounds, b: Bounds) =>
    a.right <= b.left || b.right <= a.left || a.bottom <= b.top || b.bottom <= a.top;
  const place = (at: { x: number; y: number }, nodes: ShapeNode[]) =>
    buildBlockNodes(preset, actorSpot(at, extent, nodes), nodes);
  // Giữa khung, sát phải khung và sát một tác nhân: chữ "Tác nhân" thò ra trái gốc đặt khối.
  const first = place({ x: 120, y: 150 }, boundary);
  const second = place({ x: 120, y: 150 }, [...boundary, ...first]);
  const beside = place({ x: frame.x + frame.width + 5, y: 100 }, boundary);
  for (const part of [...first, ...second, ...beside]) {
    assert.ok(apart(nodeBounds(part), nodeBounds(frame)));
  }
  for (const part of second) {
    for (const other of first) assert.ok(apart(nodeBounds(part), nodeBounds(other)));
  }
});
