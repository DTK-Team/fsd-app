import assert from "node:assert/strict";
import {
  formatPeerName,
  isRawPeerId,
  peerColor,
  peerInitials,
  sortRoomPeers,
} from "../src/lib/workspace/peerDisplay";

const HEX_A = "a1b2c3d4".repeat(8);
const HEX_B = "01234567".repeat(8);

// 1. isRawPeerId detects empty strings, raw 64-char hex EndpointIds, and exact peerId matches
{
  assert.equal(isRawPeerId("", HEX_A), true);
  assert.equal(isRawPeerId("   ", HEX_A), true);
  assert.equal(isRawPeerId(HEX_A, HEX_A), true);
  assert.equal(isRawPeerId(HEX_A.toUpperCase(), HEX_B), true);
  assert.equal(isRawPeerId("peer-1", "peer-1"), true);
  assert.equal(isRawPeerId("Minh", HEX_A), false);
  assert.equal(isRawPeerId("You", "local"), false);
}

// 2. formatPeerName never renders raw peer IDs
{
  assert.equal(formatPeerName(HEX_A, HEX_A), "Thành viên");
  assert.equal(formatPeerName("", HEX_A), "Thành viên");
  assert.equal(formatPeerName("  Lâm Thư  ", HEX_A), "Lâm Thư");
  assert.equal(formatPeerName("", "local"), "You");
  assert.equal(formatPeerName(HEX_A, "local"), "You");
  assert.equal(formatPeerName("Minh", "local"), "Minh");
}

// 3. peerInitials and peerColor are deterministic and handle Vietnamese names
{
  assert.equal(peerInitials("Nguyễn Minh Anh", HEX_A), "NA");
  assert.equal(peerInitials(HEX_A, HEX_A), "TV");
  assert.equal(peerColor("local"), "#18181b");
  assert.equal(peerColor(HEX_A), peerColor(HEX_A));
}

// 4. sortRoomPeers excludes kicked peers and orders deterministically (local -> online -> name -> peerId)
{
  const sorted = sortRoomPeers([
    { peerId: "peer-z", displayName: "An", role: "can_edit", online: false },
    { peerId: "peer-kicked", displayName: "Kicked", role: "kicked", online: false },
    { peerId: "peer-b", displayName: "An", role: "can_edit", online: true },
    { peerId: "peer-a", displayName: "An", role: "can_view", online: true },
    { peerId: "local", displayName: "You", role: "can_edit", online: true },
  ]);

  assert.deepEqual(
    sorted.map((p) => p.peerId),
    ["local", "peer-a", "peer-b", "peer-z"]
  );
}
