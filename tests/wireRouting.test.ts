import test from "node:test";
import assert from "node:assert/strict";
import type { ShapeKind, ShapeNode } from "@fsd/contract";
import { link, preset } from "../src/lib/canvas/blocks/parts";
import { buildBlockNodes } from "../src/lib/canvas/blocks/build";
import {
  indexByRef,
  resolveGeometry,
  routePath,
  writeConnector,
  type ConnectorRoute,
} from "../src/lib/canvas/connector";
import { createNode } from "../src/lib/canvas/defaults";
import { segmentCrosses } from "../src/lib/canvas/wireRouting";

// Chạy: npx esbuild tests/wireRouting.test.ts --bundle --platform=node --format=esm | node --input-type=module
const ROUTES: ConnectorRoute[] = ["elbow", "rounded", "curve", "er", "arc", "isometric", "loop"];

const block = (id: string, x: number, y: number, width: number, height: number): ShapeNode => ({
  ...createNode("rect" as ShapeKind, { x, y }, []),
  id,
  width,
  height,
});

function wire(route: ConnectorRoute, fromPort?: number, toPort?: number): ShapeNode {
  const [node] = buildBlockNodes(preset("w", "w", "", [link()]), { x: 0, y: 0 }, []);
  const end = { cap: "none", label: "" } as const;
  return {
    ...node,
    text: writeConnector({
      from: { ...end, ref: "a", port: fromPort },
      to: { ...end, ref: "b", port: toPort },
      label: "",
      route,
    }),
  };
}

/** Số đoạn của dây đi vào ruột khối (thu 2px để đi sát viền không tính). */
function crossings(node: ShapeNode, route: ConnectorRoute, blocks: ShapeNode[]): number {
  const geometry = resolveGeometry(node, indexByRef(blocks));
  const radians = (geometry.rotation * Math.PI) / 180;
  const points = routePath(geometry, route).flat.map(({ x, y }) => ({
    x: geometry.x + x * Math.cos(radians) - y * Math.sin(radians),
    y: geometry.y + x * Math.sin(radians) + y * Math.cos(radians),
  }));
  let count = 0;
  for (const part of blocks) {
    const box = {
      left: part.x + 2,
      top: part.y + 2,
      right: part.x + part.width - 2,
      bottom: part.y + part.height - 2,
    };
    for (let i = 1; i < points.length; i++) {
      if (segmentCrosses(points[i - 1], points[i], box)) count += 1;
    }
  }
  return count;
}

const A = block("a", 400, 300, 200, 120);
// Khối B ở đủ mọi phía quanh A: xa, gần, chéo, lệch ít.
const OFFSETS = [-420, -260, -150, -40, 0, 60, 240, 300, 420];
const PORTS = [undefined, 0, 2, 4, 6, 8, 10, 12, 14];

for (const route of ROUTES) {
  test(`dây "${route}" không đi xuyên khối ở mọi vị trí và điểm bắt`, () => {
    const failed: string[] = [];
    let total = 0;
    for (const dx of OFFSETS) {
      for (const dy of OFFSETS) {
        const B = block("b", 400 + dx, 300 + dy, 160, 100);
        // Hai khối đè lên nhau thì không có đường nào sạch.
        const gap = 12;
        if (
          B.x < A.x + A.width + gap &&
          B.x + B.width + gap > A.x &&
          B.y < A.y + A.height + gap &&
          B.y + B.height + gap > A.y
        ) {
          continue;
        }
        for (const fromPort of PORTS) {
          for (const toPort of PORTS) {
            total += 1;
            if (crossings(wire(route, fromPort, toPort), route, [A, B]) > 0) {
              failed.push(`dx=${dx} dy=${dy} ports=${fromPort}/${toPort}`);
            }
          }
        }
      }
    }
    assert.deepEqual(failed.slice(0, 5), [], `${failed.length}/${total} trường hợp còn xuyên khối`);
  });
}

test("dây né khối thứ ba nằm giữa đường", () => {
  const B = block("b", 900, 300, 160, 100);
  const wall = block("wall", 700, 240, 80, 260);
  for (const route of ["elbow", "rounded", "curve", "er"] as const) {
    assert.equal(crossings(wire(route), route, [A, B, wall]), 0, route);
  }
});

test("đường đơn giản đã sạch thì giữ nguyên, không đi vòng", () => {
  const B = block("b", 900, 500, 160, 100);
  const geometry = resolveGeometry(wire("elbow"), indexByRef([A, B]));
  assert.equal(geometry.path, undefined);
});
