import assert from "node:assert/strict";
import { MockAdapter } from "../src/adapters/mockAdapter";
import { useBoards } from "../src/composables/useBoards";

const store = new Map<string, string>();
Object.defineProperty(globalThis, "localStorage", {
  configurable: true,
  value: {
    getItem: (key: string) => store.get(key) ?? null,
    setItem: (key: string, value: string) => {
      store.set(key, String(value));
    },
    removeItem: (key: string) => {
      store.delete(key);
    },
  },
});

const SHARED_KEY = "fsd.workspace.sharedSpaces";
const TABS_KEY = "fsd.workspace.boardTabs";

// 1. MockAdapter.closeRoom returns owner's unshared can_edit state (matches tauriAdapter close_p2p_room)
{
  const ownerAdapter = new MockAdapter();
  const [ownerBoard] = await ownerAdapter.listBoards();
  await ownerAdapter.createRoomInvite(ownerBoard.id, "Owner");
  const closedByOwner = await ownerAdapter.closeRoom(ownerBoard.id);
  assert.equal(closedByOwner.isShared, false);
  assert.equal(closedByOwner.role, "can_edit");
  assert.equal(closedByOwner.isOwner, true);
  assert.equal(closedByOwner.peers.length, 1);
  assert.equal(closedByOwner.peers[0].peerId, "local");
}

// 2. applyRoomShareUpdate removes board from items, sharedSpaces, and boardTabs on owner-closed event
{
  store.clear();
  const ownerAdapter = new MockAdapter();
  const [ownerBoard] = await ownerAdapter.listBoards();
  const joinCode = await ownerAdapter.createRoomInvite(ownerBoard.id, "Owner");

  const guestAdapter = new MockAdapter();
  const [board] = await guestAdapter.listBoards();
  await guestAdapter.joinRoom(board.id, joinCode, "Guest");
  store.set(
    TABS_KEY,
    JSON.stringify({
      [board.id]: [
        { id: board.id, title: "Trang 1", order: 0 },
        { id: `${board.id}-t2`, title: "Trang 2", order: 1 },
      ],
    })
  );

  const { items, loadBoards, applyRoomShareUpdate } = useBoards(guestAdapter);
  await loadBoards();
  assert.equal(items.value.find((item) => item.id === board.id)?.space, "team");
  assert.ok(JSON.parse(store.get(SHARED_KEY) ?? "{}")[board.id]);

  applyRoomShareUpdate(board.id, {
    joinCode: `fsd-room:${board.id}`,
    role: "kicked",
    isShared: false,
    isOwner: false,
    peers: [],
  });

  assert.equal(
    items.value.some((item) => item.id === board.id),
    false
  );
  assert.equal(board.id in JSON.parse(store.get(SHARED_KEY) ?? "{}"), false);
  assert.equal(board.id in JSON.parse(store.get(TABS_KEY) ?? "{}"), false);
}

// 3. loadBoards drops any board reported as closed and cleans its sharedSpaces and boardTabs entries
{
  store.clear();
  const guestAdapter = new MockAdapter();
  const [board] = await guestAdapter.listBoards();
  store.set(
    SHARED_KEY,
    JSON.stringify({
      [board.id]: {
        spaceLabel: "Team Room",
        role: "Can view",
        peersOnline: 1,
        isOwner: false,
      },
    })
  );
  store.set(
    TABS_KEY,
    JSON.stringify({
      [board.id]: [
        { id: board.id, title: "Trang 1", order: 0 },
        { id: `${board.id}-t2`, title: "Trang 2", order: 1 },
      ],
    })
  );
  guestAdapter.getRoomShareState = async (boardId: string) => ({
    joinCode: `fsd-room:${boardId}`,
    role: "kicked",
    isShared: false,
    isOwner: false,
    peers: [],
  });

  const { items, loadBoards } = useBoards(guestAdapter);
  await loadBoards();
  assert.equal(
    items.value.some((item) => item.id === board.id),
    false
  );
  assert.equal(board.id in JSON.parse(store.get(SHARED_KEY) ?? "{}"), false);
  assert.equal(board.id in JSON.parse(store.get(TABS_KEY) ?? "{}"), false);
}
