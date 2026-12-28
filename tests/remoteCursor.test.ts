import assert from "node:assert/strict";
import { projectRemoteCursor, screenToWorld, worldToScreen } from "../src/lib/canvas/remoteCursor";

// 1. Roundtrip screen <-> world with pan & zoom
{
  const vp = { x: -200, y: 100, scale: 2 };
  const world = screenToWorld({ x: 300, y: 200 }, vp);
  assert.deepEqual(world, { x: 250, y: 50 });
  const back = worldToScreen(world, vp);
  assert.deepEqual(back, { x: 300, y: 200 });
}

// 2. Peer inside viewport is NOT offscreen
{
  const projected = projectRemoteCursor(
    { x: 400, y: 300 },
    { x: 0, y: 0, scale: 1 },
    { width: 1000, height: 600 }
  );
  assert.equal(projected.offscreen, false);
  assert.equal(projected.edge, null);
  assert.equal(projected.x, 400);
  assert.equal(projected.y, 300);
}

// 3. Peer in region 2 to the right of region 1 pins to right edge pointing right (0 deg)
{
  const projected = projectRemoteCursor(
    { x: 2500, y: 300 },
    { x: 0, y: 0, scale: 1 },
    { width: 1000, height: 600 },
    16
  );
  assert.equal(projected.offscreen, true);
  assert.equal(projected.edge, "right");
  assert.equal(projected.x, 984);
  assert.equal(projected.y, 300);
  assert.equal(Math.round(projected.angleDeg), 0);
}

// 4. Peer to the left pins to left edge pointing left (180 deg)
{
  const projected = projectRemoteCursor(
    { x: -1200, y: 300 },
    { x: 0, y: 0, scale: 1 },
    { width: 1000, height: 600 },
    16
  );
  assert.equal(projected.offscreen, true);
  assert.equal(projected.edge, "left");
  assert.equal(projected.x, 16);
  assert.equal(projected.y, 300);
  assert.equal(Math.abs(Math.round(projected.angleDeg)), 180);
}

// 5. Peer above / below pins to top / bottom edge
{
  const above = projectRemoteCursor(
    { x: 500, y: -800 },
    { x: 0, y: 0, scale: 1 },
    { width: 1000, height: 600 },
    16
  );
  assert.equal(above.offscreen, true);
  assert.equal(above.edge, "top");
  assert.equal(above.y, 16);

  const below = projectRemoteCursor(
    { x: 500, y: 2000 },
    { x: 0, y: 0, scale: 1 },
    { width: 1000, height: 600 },
    16
  );
  assert.equal(below.offscreen, true);
  assert.equal(below.edge, "bottom");
  assert.equal(below.y, 584);
}

console.log("remoteCursor tests passed");
