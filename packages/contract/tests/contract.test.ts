import test from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { resolve, dirname } from "node:path";
import { fileURLToPath } from "node:url";

import {
  SHAPE_KINDS,
  type BoardCommand,
  type BoardDelta,
  type BoardSnapshot,
  type EphemeralPayload,
  type ShapeNode,
} from "../src/index.ts";

const __dirname = dirname(fileURLToPath(import.meta.url));
const repoRoot = resolve(__dirname, "../../..");

test("SHAPE_KINDS matches document.schema.json enum", () => {
  const docSchema = JSON.parse(
    readFileSync(resolve(repoRoot, "schemas/document.schema.json"), "utf8")
  );
  assert.deepEqual([...SHAPE_KINDS], docSchema.$defs.ShapeKind.enum);
});

test("TypeScript contract shapes cover every shape kind, BoardSnapshot, BoardCommand, BoardDelta, EphemeralPayload", () => {
  const nodes: ShapeNode[] = SHAPE_KINDS.map((kind, i) => ({
    id: `node-${i}`,
    kind,
    x: 10 * i,
    y: 20 * i,
    width: 120,
    height: 40,
    rotation: 0,
    zIndex: i,
    style: {
      fill: "#ffffff",
      stroke: "#000000",
      strokeWidth: 1,
      borderRadius: 4,
      fontSize: 14,
      color: "#111111",
      opacity: 1,
    },
    locked: false,
    visible: true,
    groupId: i % 2 === 0 ? "grp-1" : null,
    name: `${kind}-${i}`,
    text: kind === "text" ? "Hello" : null,
    assetRef: kind === "image" ? "assets/pic.png" : null,
  }));

  const snapshot: BoardSnapshot = {
    meta: {
      id: "board-01",
      title: "Demo",
      schemaVersion: 1,
      appVersion: "0.1.0",
      createdAt: "2026-12-16T09:00:00Z",
      updatedAt: "2026-12-16T10:00:00Z",
    },
    nodes,
    snapshots: [],
  };

  const cmd: BoardCommand = {
    type: "CommitTransform",
    transforms: [
      {
        id: "node-0",
        x: 50,
        y: 60,
        width: 140,
        height: 45,
        rotation: 10,
      },
    ],
  };

  const delta: BoardDelta = {
    added: [nodes[0]],
    updated: [],
    removedIds: ["old-1"],
  };

  const ephemeral: EphemeralPayload = {
    peerId: "peer-1",
    peerName: "Văn Đạt",
    cursor: { x: 100, y: 200 },
    selectedIds: ["node-0"],
    draggingGhost: [{ id: "node-0", x: 55, y: 65 }],
  };

  assert.equal(snapshot.nodes.length, SHAPE_KINDS.length);
  assert.equal(cmd.type, "CommitTransform");
  assert.equal(delta.added.length, 1);
  assert.equal(ephemeral.draggingGhost?.length, 1);
});

test("Extended ShapeStyle fields and enums match document.schema.json", () => {
  const docSchema = JSON.parse(
    readFileSync(resolve(repoRoot, "schemas/document.schema.json"), "utf8")
  );
  const styleProps = docSchema.$defs.ShapeStyle.properties;
  assert.deepEqual(styleProps.gradientDirection.enum, ["south", "north", "east", "west"]);
  assert.deepEqual(styleProps.strokeStyle.enum, ["solid", "dashed", "dotted"]);
  assert.deepEqual(styleProps.textAlign.enum, ["left", "center", "right"]);
  assert.deepEqual(styleProps.verticalAlign.enum, ["top", "middle", "bottom"]);
  assert.deepEqual(styleProps.shadowDirection.enum, [
    "bottom-right",
    "bottom",
    "bottom-left",
    "right",
    "left",
    "top-right",
    "top",
    "top-left",
  ]);
  for (const key of [
    "gradientEnabled",
    "gradientColor",
    "shadow",
    "sketch",
    "fontFamily",
    "fontBold",
    "fontItalic",
    "textUnderline",
    "textStrikethrough",
    "wordWrap",
    "textBgColor",
    "textBorderColor",
    "flipH",
    "flipV",
  ]) {
    assert.ok(key in styleProps, `Missing ShapeStyle property in schema: ${key}`);
  }
});
