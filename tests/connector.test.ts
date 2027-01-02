import test from "node:test";
import assert from "node:assert/strict";
import type { ShapeKind, ShapeNode } from "@fsd/contract";
import { link, preset } from "../src/lib/canvas/blocks/parts";
import { buildBlockNodes } from "../src/lib/canvas/blocks/build";
import {
  capPaths,
  endPoints,
  findTargetAt,
  indexByRef,
  isConnector,
  nearestPort,
  portsOf,
  readConnector,
  remapConnector,
  resolveGeometry,
  routePath,
  toVia,
  writeConnector,
  type ConnectorGeometry,
} from "../src/lib/canvas/connector";
import { refOf } from "../src/lib/canvas/connector";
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
  const entity = buildBlockNodes(getBlock("cdm-weak-entity")!, { x: 0, y: 0 }, []);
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
  const refs = new Set(nodes.map(refOf));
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

test("dây cong và dây vuông góc bám giữa cạnh khối, đoạn gấp đi theo trục màn hình", () => {
  const index = indexByRef([make("a", 0, 0), make("b", 300, 40)]);
  for (const id of ["link-curve", "link-elbow"]) {
    const [node] = buildBlockNodes(getBlock(id)!, { x: 0, y: 0 }, []);
    const connector = readConnector(node);
    assert.ok(connector.route);
    const text = writeConnector({
      ...connector,
      from: { ...connector.from, ref: "a" },
      to: { ...connector.to, ref: "b" },
    });
    const geometry = resolveGeometry({ ...node, text }, index);
    const { from, to } = endPoints(geometry);
    assert.deepEqual([from.x, from.y, Math.round(to.x), Math.round(to.y)], [100, 30, 300, 70]);
    const path = routePath(geometry, connector.route);
    const radians = (geometry.rotation * Math.PI) / 180;
    const world = path.points.map(({ x, y }) => [
      Math.round(from.x + x * Math.cos(radians) - y * Math.sin(radians)),
      Math.round(from.y + x * Math.sin(radians) + y * Math.cos(radians)),
    ]);
    assert.deepEqual(world, [
      [100, 30],
      [200, 30],
      [200, 70],
      [300, 70],
    ]);
    // Mũi tên đi vào khối theo phương ngang, không theo đường chéo nối hai đầu.
    assert.equal(Math.round(path.to.angle + geometry.rotation), 0);
  }
});

test("vòng tự nối ôm góc trên phải của một khối, kể cả khi khối di chuyển", () => {
  const [node] = buildBlockNodes(getBlock("link-loop")!, { x: 0, y: 0 }, []);
  const connector = readConnector(node);
  const text = writeConnector({
    ...connector,
    from: { ...connector.from, ref: "a" },
    to: { ...connector.to, ref: "a" },
  });
  const geometry = resolveGeometry({ ...node, text }, indexByRef([make("a", 200, 100)]));
  const { from, to } = endPoints(geometry);
  assert.deepEqual([from.x, from.y, to.x, to.y].map(Math.round), [300, 115, 275, 100]);
});

test("điểm gấp đi theo khối được nối và lưu được qua chuỗi dây", () => {
  const [node] = buildBlockNodes(getBlock("link-poly")!, { x: 0, y: 0 }, []);
  const connector = readConnector(node);
  const linked = {
    ...node,
    text: writeConnector({
      ...connector,
      from: { ...connector.from, ref: "a" },
      to: { ...connector.to, ref: "b" },
      via: [
        toVia({ x: 50, y: 200 }, [
          { x: 50, y: 30 },
          { x: 350, y: 30 },
        ]),
      ],
    }),
  };
  const near = (nodes: ShapeNode[]) => {
    const [point] = resolveGeometry(linked, indexByRef(nodes)).via!;
    return [Math.round(point.x), Math.round(point.y)];
  };
  assert.deepEqual(near([make("a", 0, 0), make("b", 300, 0)]), [50, 200]);
  assert.deepEqual(near([make("a", 10, 20), make("b", 310, 20)]), [60, 220]);
});

test("mọi kiểu đường đều ra path hợp lệ, kể cả khi hai đầu thẳng hàng", () => {
  const routes = ["curve", "elbow", "rounded", "arc", "loop", "poly", "isometric", "er"] as const;
  for (const route of routes) {
    for (const rotation of [0, 37, 90, 180]) {
      const path = routePath({ x: 5, y: 5, length: 120, rotation }, route);
      assert.doesNotMatch(path.data, /NaN|Infinity|e-/, route);
      assert.ok(
        [path.from.angle, path.to.angle, path.middle.x, path.middle.y].every(Number.isFinite)
      );
    }
  }
});

test("mũi tên là hình đặc đuôi khoét, nằm đúng đầu dây", () => {
  const end = { ref: null, label: "" };
  const connector = {
    from: { ...end, cap: "none" },
    to: { ...end, cap: "arrow" },
    label: "",
  } as const;
  const { open, closed, solid } = capPaths(connector, 100);
  assert.equal(solid, "M100 0L90 -5L92.5 0L90 5Z");
  assert.equal(open + closed, "");
});

test("16 điểm bắt chia đều viền; dây bám đúng điểm và đi theo khối", () => {
  const ports = portsOf("a", [make("a", 0, 0)]).map(({ x, y }) => [x, y]);
  assert.equal(ports.length, 16);
  assert.deepEqual(ports.slice(0, 5), [
    [0, 0],
    [25, 0],
    [50, 0],
    [75, 0],
    [100, 0],
  ]);
  assert.deepEqual(
    [ports[8], ports[12]],
    [
      [100, 60],
      [0, 60],
    ]
  );
  assert.equal(nearestPort("a", { x: 52, y: -4 }, [make("a", 0, 0)]), 2);
  assert.equal(nearestPort("a", { x: 50, y: 30 }, [make("a", 0, 0)]), undefined);

  const [node] = buildBlockNodes(getBlock("link-elbow")!, { x: 0, y: 0 }, []);
  const connector = readConnector(node);
  // Ra giữa cạnh phải của "a", vào giữa cạnh trên của "b": đường hình chữ L.
  const text = writeConnector({
    ...connector,
    from: { ...connector.from, ref: "a", port: 6 },
    to: { ...connector.to, ref: "b", port: 2 },
  });
  const geometry = resolveGeometry(
    { ...node, text },
    indexByRef([make("a", 0, 0), make("b", 300, 200)])
  );
  const { from, to } = endPoints(geometry);
  assert.deepEqual([from.x, from.y, to.x, to.y].map(Math.round), [100, 30, 350, 200]);
  const path = routePath(geometry, connector.route);
  assert.equal(Math.round(path.from.angle + geometry.rotation), 0);
  assert.equal(Math.round(path.to.angle + geometry.rotation), 90);
});

test("khối di chuyển làm dây phải xuyên qua thì điểm bắt nhảy sang phía bên kia, rồi trở lại", () => {
  const ellipseStyle = { ...make("x", 0, 0).style, borderRadius: ELLIPSE_RADIUS };
  for (const style of [make("x", 0, 0).style, ellipseStyle]) {
    const wired = wire("a", "b");
    const connector = readConnector(wired);
    // Đích "b" bắt ở cạnh dưới (điểm 10).
    const text = writeConnector({ ...connector, to: { ...connector.to, port: 10 } });
    const endAt = (sourceY: number) => {
      const index = indexByRef([make("a", 0, sourceY), make("b", 0, 300, { style })]);
      return endPoints(resolveGeometry({ ...wired, text }, index)).to;
    };
    assert.equal(Math.round(endAt(600).y), 360); // nguồn ở dưới: giữ cạnh dưới
    assert.equal(Math.round(endAt(0).y), 300); // nguồn ở trên: chuyển lên cạnh trên
  }
});
