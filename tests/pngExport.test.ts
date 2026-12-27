import assert from "node:assert/strict";
import type { ShapeNode } from "@drawteam/contract";
import { writeConnector } from "../src/lib/canvas/connector";
import { membershipOf } from "../src/lib/canvas/membership";
import {
  deduplicateExportFilenames,
  estimateExportPixelSize,
  listExportableFrames,
  resolveExportTargets,
  sanitizeExportFilename,
} from "../src/lib/export/pngExport";

function makeNode(overrides: Partial<ShapeNode> & { id: string }): ShapeNode {
  return {
    id: overrides.id,
    kind: overrides.kind ?? "rect",
    name: overrides.name,
    x: overrides.x ?? 0,
    y: overrides.y ?? 0,
    width: overrides.width ?? 100,
    height: overrides.height ?? 50,
    rotation: overrides.rotation ?? 0,
    zIndex: overrides.zIndex ?? 0,
    visible: overrides.visible ?? true,
    locked: overrides.locked ?? false,
    groupId: overrides.groupId,
    assetRef: overrides.assetRef,
    text: overrides.text,
    style: overrides.style ?? {
      fill: "#FFFFFF",
      stroke: "#09090B",
      strokeWidth: 1,
      borderRadius: 0,
      opacity: 1,
      fontSize: 14,
      color: "#09090B",
    },
    extra: overrides.extra,
  };
}

// 1. sanitizeExportFilename (incl. 0x7f DEL & reserved names) & deduplicateExportFilenames
{
  assert.equal(sanitizeExportFilename("Login Screen", "export"), "Login Screen.png");
  assert.equal(sanitizeExportFilename("Login: Screen / v1*", "export"), "Login_ Screen _ v1_.png");
  assert.equal(sanitizeExportFilename("A\x7fB", "export"), "AB.png");
  assert.equal(sanitizeExportFilename("Login..v2", "export"), "Login..v2.png");
  assert.equal(sanitizeExportFilename("  ...  ", "export"), "export.png");
  assert.equal(sanitizeExportFilename("CON", "export"), "CON_.png");
  assert.equal(sanitizeExportFilename("Home.png", "export"), "Home.png");

  const deduped = deduplicateExportFilenames([
    "Login.png",
    "login.png",
    "Dashboard.png",
    "Login.png",
  ]);
  assert.deepEqual(deduped, ["Login.png", "login (2).png", "Dashboard.png", "Login (3).png"]);
}

// 2. listExportableFrames ignores hidden frames and assigns fallback names
{
  const nodes: ShapeNode[] = [
    makeNode({
      id: "f1",
      kind: "frame",
      name: "Login",
      x: 0,
      y: 0,
      width: 400,
      height: 600,
      zIndex: 1,
    }),
    makeNode({ id: "r1", kind: "rect", x: 10, y: 10, width: 80, height: 40, zIndex: 2 }),
    makeNode({ id: "f2", kind: "frame", x: 500, y: 0, width: 1280, height: 800, zIndex: 3 }),
    makeNode({
      id: "f3",
      kind: "frame",
      name: "Hidden",
      visible: false,
      x: 0,
      y: 700,
      width: 300,
      height: 200,
      zIndex: 4,
    }),
  ];

  const frames = listExportableFrames(nodes);
  assert.equal(frames.length, 2);
  assert.deepEqual(
    frames.map((f) => ({ id: f.id, label: f.label, width: f.width, height: f.height })),
    [
      { id: "f1", label: "Login", width: 400, height: 600 },
      { id: "f2", label: "Frame #2", width: 1280, height: 800 },
    ]
  );
}

// 3. resolveExportTargets for "all" clips child bounds to Frame and includes label headroom
{
  const nodes: ShapeNode[] = [
    makeNode({
      id: "f1",
      kind: "frame",
      name: "Screen",
      x: 100,
      y: 100,
      width: 400,
      height: 300,
      zIndex: 1,
    }),
    // Clipped child sticking 300px outside Frame's right edge — should NOT bloat export width
    makeNode({
      id: "clipped",
      kind: "rect",
      x: 450,
      y: 120,
      width: 350,
      height: 80,
      zIndex: 2,
      groupId: membershipOf("clipped", "f1"),
    }),
    makeNode({ id: "r1", kind: "rect", x: 600, y: 200, width: 100, height: 80, zIndex: 3 }),
    makeNode({
      id: "hidden",
      kind: "rect",
      visible: false,
      x: 2000,
      y: 2000,
      width: 100,
      height: 100,
      zIndex: 4,
    }),
  ];

  const targets = resolveExportTargets({
    scope: "all",
    nodes,
    selectedIds: [],
    frameIds: [],
    boardTitle: "My Board.fsd",
  });

  assert.equal(targets.length, 1);
  assert.equal(targets[0].filename, "My Board.png");
  assert.equal(targets[0].includeNodeIds, null);
  // x: 100 - 24 = 76; right: 700 + 24 = 724 => width = 648 (clipped child clamped to 500!)
  // y: 100 - 22 (frame label) - 24 = 54; bottom: 400 + 24 = 424 => height = 370
  assert.deepEqual(targets[0].rect, { x: 76, y: 54, width: 648, height: 370 });
}

// 4. resolveExportTargets for "selection" handles clipped & locked children and explicit child selection
{
  const nodes: ShapeNode[] = [
    makeNode({
      id: "f1",
      kind: "frame",
      name: "Card",
      x: 50,
      y: 50,
      width: 300,
      height: 200,
      zIndex: 1,
    }),
    makeNode({ id: "child", kind: "button", x: 80, y: 90, width: 100, height: 40, zIndex: 2 }),
    makeNode({
      id: "locked-child",
      kind: "text",
      locked: true,
      x: 80,
      y: 140,
      width: 120,
      height: 24,
      zIndex: 3,
    }),
    makeNode({
      id: "clipped-child",
      kind: "rect",
      x: 320,
      y: 80,
      width: 100,
      height: 40,
      zIndex: 4,
      groupId: membershipOf("clipped-child", "f1"),
    }),
    makeNode({ id: "outside", kind: "rect", x: 600, y: 50, width: 100, height: 100, zIndex: 5 }),
  ];

  // Selecting only the Frame includes all children (locked + clipped)
  const targets = resolveExportTargets({
    scope: "selection",
    nodes,
    selectedIds: ["f1"],
    frameIds: [],
    boardTitle: "Wireframe",
  });
  assert.equal(targets.length, 1);
  assert.equal(targets[0].filename, "Card.png");
  assert.ok(targets[0].includeNodeIds?.has("f1"));
  assert.ok(targets[0].includeNodeIds?.has("child"));
  assert.ok(targets[0].includeNodeIds?.has("locked-child"));
  assert.ok(targets[0].includeNodeIds?.has("clipped-child"));
  assert.equal(targets[0].includeNodeIds?.has("outside"), false);

  // Selecting Frame + clipped child does NOT pull in unselected siblings
  const partial = resolveExportTargets({
    scope: "selection",
    nodes,
    selectedIds: ["f1", "clipped-child"],
    frameIds: [],
    boardTitle: "Wireframe",
  });
  assert.equal(partial.length, 1);
  assert.ok(partial[0].includeNodeIds?.has("f1"));
  assert.ok(partial[0].includeNodeIds?.has("clipped-child"));
  assert.equal(partial[0].includeNodeIds?.has("child"), false);
  assert.equal(partial[0].includeNodeIds?.has("locked-child"), false);
}

// 5. resolveExportTargets for "frames" respects rotation and deduplicates filenames
{
  const nodes: ShapeNode[] = [
    makeNode({
      id: "f1",
      kind: "frame",
      name: "Login",
      x: 10,
      y: 20,
      width: 420,
      height: 640,
      zIndex: 1,
    }),
    makeNode({
      id: "f2",
      kind: "frame",
      name: "Login",
      x: 500,
      y: 20,
      width: 200,
      height: 100,
      rotation: 90,
      zIndex: 2,
    }),
  ];

  const targets = resolveExportTargets({
    scope: "frames",
    nodes,
    selectedIds: [],
    frameIds: ["f1", "f2"],
    boardTitle: "App",
  });

  assert.equal(targets.length, 2);
  assert.equal(targets[0].filename, "Login.png");
  assert.deepEqual(targets[0].rect, { x: 10, y: 20, width: 420, height: 640 });
  assert.equal(targets[1].filename, "Login (2).png");
  // Rotated 90° around (500, 20): x spans [400, 500], y spans [20, 220]
  assert.deepEqual(targets[1].rect, { x: 400, y: 20, width: 100, height: 200 });
}

// 6. Locked connector resolves live geometry between moved endpoints
{
  const a = makeNode({ id: "a", x: 100, y: 100, width: 100, height: 50, zIndex: 1 });
  const b = makeNode({ id: "b", x: 400, y: 100, width: 100, height: 50, zIndex: 2 });
  const conn = makeNode({
    id: "c1",
    kind: "rect",
    locked: true,
    x: 0,
    y: 0,
    width: 10,
    height: 2,
    zIndex: 3,
    text: writeConnector({
      from: { ref: "a", cap: "none", label: "" },
      to: { ref: "b", cap: "arrow", label: "" },
    }),
  });
  const targets = resolveExportTargets({
    scope: "selection",
    nodes: [a, b, conn],
    selectedIds: ["c1"],
    frameIds: [],
    boardTitle: "Flow",
  });
  assert.equal(targets.length, 1);
  // Connector goes from right of a (200, 125) to left of b (400, 125)
  assert.ok(targets[0].rect.x >= 150 && targets[0].rect.x <= 180);
  assert.ok(targets[0].rect.width >= 200);
}

// 7. estimateExportPixelSize detects oversized canvas
{
  const ok = estimateExportPixelSize({ x: 0, y: 0, width: 1000, height: 800 }, 2);
  assert.deepEqual(ok, { width: 2000, height: 1600, exceedsLimit: false });

  const huge = estimateExportPixelSize({ x: 0, y: 0, width: 6000, height: 5000 }, 3);
  assert.equal(huge.exceedsLimit, true);
}

console.log("pngExport tests passed");
