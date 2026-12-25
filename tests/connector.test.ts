import test from "node:test";
import assert from "node:assert/strict";
import type { ShapeKind, ShapeNode } from "@drawteam/contract";
import { link, preset } from "../src/lib/canvas/blocks/parts";
import { buildBlockNodes } from "../src/lib/canvas/blocks/build";
import {
  capPaths,
  endPoints,
  findTargetAt,
  indexByRef,
  isConnector,
  readConnector,
  remapConnector,
  resolveGeometry,
  writeConnector,
  type ConnectorGeometry,
} from "../src/lib/canvas/connector";
import { createNode } from "../src/lib/canvas/defaults";
import { getBlock } from "../src/lib/canvas/library";
import { readField, resolveTextEdit } from "../src/lib/canvas/textEdit";
import { ELLIPSE_RADIUS } from "../src/lib/canvas/tokens";

// Chạy: npx esbuild tests/connector.test.ts --bundle --platform=node --format=esm | node --input-type=module
const make = (id: string, x: number, y: number, patch: Partial<ShapeNode> = {}): ShapeNode => ({
  ...createNode("rect" as ShapeKind, { x, y }, []),
  id,
  width: 100,
  height: 60,
  ...patch,
});
const wire = (from: string | null, to: string | null): ShapeNode => {
  const [node] = buildBlockNodes(preset("w", "w", "", [link()]), { x: 0, y: 0 }, []);
  const end = { cap: "none", label: "" } as const;
  return {
    ...node,
    text: writeConnector({ from: { ...end, ref: from }, to: { ...end, ref: to }, label: "" }),
  };
};
const ends = (geometry: ConnectorGeometry) => {
  const { from, to } = endPoints(geometry);
  return [from.x, from.y, to.x, to.y].map((value) => Math.round(value));
};

// Happy path
test("a wire joins the facing borders of two blocks and runs straight", () => {
  const index = indexByRef([make("a", 0, 0), make("b", 300, 20)]);
  assert.deepEqual(ends(resolveGeometry(wire("a", "b"), index)), [100, 40, 300, 40]);
});

test("the wire follows a block while it is being dragged", () => {
  const index = indexByRef([make("a", 0, 0), make("b", 300, 0)]);
  const shift = { ids: new Set(["b"]), dx: 50, dy: 0 };
  assert.deepEqual(ends(resolveGeometry(wire("a", "b"), index, { shift })), [100, 30, 350, 30]);
});

test("a component is one target: the wire uses the bounds of the whole group", () => {
  const entity = buildBlockNodes(getBlock("cdm-entity")!, { x: 0, y: 0 }, []);
  const ref = entity[0].groupId!;
  const [, , toX] = ends(
    resolveGeometry(wire("a", ref), indexByRef([make("a", -300, 0), ...entity]))
  );
  assert.equal(toX, 0);
  assert.equal(findTargetAt({ x: 100, y: 50 }, entity), ref);
});

test("samples are connected as soon as they are created", () => {
  const nodes = buildBlockNodes(getBlock("cdm-sample-one-many")!, { x: 0, y: 0 }, []);
  const node = nodes.find(isConnector)!;
  const { from, to } = readConnector(node);
  const refs = new Set(nodes.map((item) => item.groupId));
  assert.ok(from.ref && to.ref && refs.has(from.ref) && refs.has(to.ref) && from.ref !== to.ref);
  assert.equal(Math.round(node.width), 180);
});

test("labels are edited one by one and cardinality redraws the crow foot", () => {
  const [node] = buildBlockNodes(getBlock("cdm-one-many")!, { x: 0, y: 0 }, []);
  assert.deepEqual(
    [0, 1, 2].map((i) => readField(node, i)),
    ["quan hệ", "1,1", "0,n"]
  );
  const result = resolveTextEdit(node, 2, "1,1");
  assert.equal(result.type, "save");
  if (result.type !== "save") return;
  const before = capPaths(readConnector(node), 180);
  const after = capPaths(readConnector({ ...node, text: result.text }), 180);
  assert.ok(before.closed !== "" && after.closed === "");
});

// Biên
test("an ellipse is touched on its curve, not on its bounding box", () => {
  const ellipse = make("e", 0, 0, {
    style: { ...make("s", 0, 0).style, borderRadius: ELLIPSE_RADIUS },
  });
  const node = { ...wire("e", null), x: 0, y: 0 };
  const override = { side: "to", point: { x: 250, y: 230 }, ref: null } as const;
  const [x, y] = ends(resolveGeometry(node, indexByRef([ellipse]), { override }));
  assert.ok(Math.abs(((x - 50) / 50) ** 2 + ((y - 30) / 30) ** 2 - 1) < 0.05);
});

test("snapping reaches 8 px outside a block, not 9", () => {
  const nodes = [make("a", 0, 0)];
  assert.equal(findTargetAt({ x: 108, y: 30 }, nodes), "a");
  assert.equal(findTargetAt({ x: 109, y: 30 }, nodes), null);
});

test("a wire never collapses to zero length", () => {
  const nodes = [make("a", 0, 0), make("b", 0, 0)];
  const geometry = resolveGeometry(wire("a", "b"), indexByRef(nodes));
  assert.ok(geometry.length >= 1 && Number.isFinite(geometry.rotation));
});

// Negative
test("a wire keeps its last place when the block it was joined to is gone", () => {
  const node = { ...wire("gone", null), x: 5, y: 6, width: 100, rotation: 0 };
  assert.deepEqual(ends(resolveGeometry(node, indexByRef([]))), [5, 6, 105, 6]);
});

test("frames, other wires, thin lines and the opposite end are never snap targets", () => {
  const frame = make("f", 0, 0, { kind: "frame" });
  const line = make("l", 0, 30, { height: 1 });
  assert.equal(findTargetAt({ x: 50, y: 30 }, [frame, line, wire(null, null)]), null);
  assert.equal(findTargetAt({ x: 50, y: 30 }, [make("a", 0, 0)], "a"), null);
});

test("corrupt wire data and plain rectangles do not crash", () => {
  const broken = make("x", 0, 0, { text: "@connector:{oops" });
  assert.deepEqual(readConnector(broken).from.ref, null);
  assert.equal(isConnector(make("a", 0, 0)), false);
  assert.equal(isConnector(undefined), false);
  assert.equal(resolveTextEdit(broken, 0, "a".repeat(201)).type, "invalid");
});

test("duplicating a wire alone detaches it from the originals", () => {
  const text = wire("a", "b").text;
  const copy = readConnector({
    ...wire(null, null),
    text: remapConnector(text, new Map([["a", "a2"]])),
  });
  assert.deepEqual([copy.from.ref, copy.to.ref], ["a2", null]);
  assert.equal(remapConnector("chữ thường", new Map()), "chữ thường");
});
