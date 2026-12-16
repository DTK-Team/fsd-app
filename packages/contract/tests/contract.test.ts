import test from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { resolve, dirname } from "node:path";
import { fileURLToPath } from "node:url";

import {
  INVALID_FSD_MESSAGE,
  SHAPE_KINDS,
  validateBoardMeta,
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
    readFileSync(resolve(repoRoot, "schemas/document.schema.json"), "utf8"),
  );
  assert.deepEqual([...SHAPE_KINDS], docSchema.$defs.ShapeKind.enum);
});

test("validateBoardMeta accepts valid manifest and rejects invalid ones", () => {
  const valid = validateBoardMeta({
    id: "board-01",
    title: "Sprint 1 Wireframe",
    schemaVersion: 1,
    appVersion: "0.1.0",
    createdAt: "2026-12-16T09:00:00Z",
    updatedAt: "2026-12-16T10:00:00Z",
  });
  assert.equal(valid.id, "board-01");

  assert.throws(
    () =>
      validateBoardMeta({
        id: "board-01",
        title: "Broken",
        appVersion: "0.1.0",
        createdAt: "2026-12-16T09:00:00Z",
        updatedAt: "2026-12-16T10:00:00Z",
      }),
    (err: unknown) => {
      const ce = err as { code: string; message: string };
      return (
        ce.code === "INVALID_FSD_MANIFEST" &&
        ce.message === INVALID_FSD_MESSAGE
      );
    },
  );

  assert.throws(() =>
    validateBoardMeta({
      id: "board-01",
      title: "Bad Date",
      schemaVersion: 1,
      appVersion: "0.1.0",
      createdAt: "not-a-date",
      updatedAt: "2026-12-16T10:00:00Z",
    }),
  );

  assert.throws(() =>
    validateBoardMeta({
      id: "board-01",
      title: "Extra Field",
      schemaVersion: 1,
      appVersion: "0.1.0",
      createdAt: "2026-12-16T09:00:00Z",
      updatedAt: "2026-12-16T10:00:00Z",
      extra: true,
    }),
  );
});

test("TypeScript contract shapes cover 7 v1 blocks, BoardSnapshot, BoardCommand, BoardDelta, EphemeralPayload", () => {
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
    id: "node-0",
    x: 50,
    y: 60,
    width: 140,
    height: 45,
    rotation: 10,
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

  assert.equal(snapshot.nodes.length, 7);
  assert.equal(cmd.type, "CommitTransform");
  assert.equal(delta.added.length, 1);
  assert.equal(ephemeral.draggingGhost?.length, 1);
});
