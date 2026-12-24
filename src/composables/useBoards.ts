import { computed, ref } from "vue";
import type { BoardMeta } from "@drawteam/contract";
import type { BackendAdapter } from "../adapters/backendAdapter";
import { validateBoardName } from "../lib/home/boardValidation";

export type WorkspaceFilter = "all" | "solo" | "team";
export type WorkspaceViewMode = "list" | "grid";
export type SpaceKind = "solo" | "team";
export type MemberRole = "owner" | "edit" | "view";

export interface WorkspaceBoardItem {
  id: string;
  name: string;
  space: SpaceKind;
  spaceLabel: string;
  role: "Local" | "Can edit" | "Can view";
  peersOnline: number;
  updatedAt: string;
  meta: BoardMeta;
}

export interface RoomMember {
  id: string;
  initials: string;
  name: string;
  sub: string;
  role: MemberRole;
  badge?: string;
  tag?: string;
  color: string;
}

const DEFAULT_SEED_ITEMS: WorkspaceBoardItem[] = [
  {
    id: "1",
    name: "checkout-flow.fsd",
    space: "solo",
    spaceLabel: "Solo (Local)",
    role: "Local",
    peersOnline: 0,
    updatedAt: "Vừa xong",
    meta: {
      id: "1",
      title: "checkout-flow",
      schemaVersion: 1,
      updatedAt: new Date().toISOString(),
    } as BoardMeta,
  },
  {
    id: "2",
    name: "onboarding-v1.fsd",
    space: "team",
    spaceLabel: "Core",
    role: "Can edit",
    peersOnline: 3,
    updatedAt: "2 phút trước",
    meta: {
      id: "2",
      title: "onboarding-v1",
      schemaVersion: 1,
      updatedAt: new Date().toISOString(),
    } as BoardMeta,
  },
  {
    id: "3",
    name: "billing-audit.fsd",
    space: "team",
    spaceLabel: "Design",
    role: "Can view",
    peersOnline: 1,
    updatedAt: "1 giờ trước",
    meta: {
      id: "3",
      title: "billing-audit",
      schemaVersion: 1,
      updatedAt: new Date().toISOString(),
    } as BoardMeta,
  },
];

const INITIAL_ROOM_MEMBERS: RoomMember[] = [
  {
    id: "u1",
    initials: "LT",
    name: "Lâm Thư (Bạn)",
    sub: "Toàn quyền quản lý phòng",
    role: "owner",
    badge: "Chủ phòng",
    color: "#18181b",
  },
  {
    id: "u2",
    initials: "M",
    name: "Minh",
    sub: "Đã cấp quyền chỉnh sửa",
    role: "edit",
    color: "#10b981",
  },
  {
    id: "u3",
    initials: "A",
    name: "An",
    sub: "Đang xem · Mặc định",
    role: "view",
    color: "#7c3aed",
  },
  {
    id: "u4",
    initials: "H",
    name: "Huy",
    sub: "Vừa vào bằng link · Chỉ xem",
    role: "view",
    tag: "Mới vào",
    color: "#d97706",
  },
];

function mapBoardMetaToItem(board: BoardMeta): WorkspaceBoardItem {
  const rawName = board.title?.trim() || board.id;
  const name = rawName.toLowerCase().endsWith(".fsd") ? rawName : `${rawName}.fsd`;
  return {
    id: board.id,
    name,
    space: "solo",
    spaceLabel: "Solo (Local)",
    role: "Local",
    peersOnline: 0,
    updatedAt: board.updatedAt || "Vừa xong",
    meta: board,
  };
}

export function useBoards(adapter: BackendAdapter) {
  const items = ref<WorkspaceBoardItem[]>([]);
  const loading = ref(false);
  const error = ref<string | null>(null);
  const activeFilter = ref<WorkspaceFilter>("all");
  const activeView = ref<WorkspaceViewMode>("list");
  const searchQuery = ref("");
  const roomMembers = ref<RoomMember[]>(INITIAL_ROOM_MEMBERS.map((m) => ({ ...m })));

  const soloBoards = computed<BoardMeta[]>(() =>
    items.value.filter((i) => i.space === "solo").map((i) => i.meta)
  );

  const filteredItems = computed<WorkspaceBoardItem[]>(() => {
    const q = searchQuery.value.trim().toLowerCase();
    return items.value.filter((item) => {
      const matchSpace = activeFilter.value === "all" || item.space === activeFilter.value;
      const matchQuery =
        !q || item.name.toLowerCase().includes(q) || item.spaceLabel.toLowerCase().includes(q);
      return matchSpace && matchQuery;
    });
  });

  const groupedTeamItems = computed<Record<string, WorkspaceBoardItem[]>>(() => {
    const groups: Record<string, WorkspaceBoardItem[]> = {};
    for (const item of filteredItems.value) {
      if (item.space !== "team") continue;
      (groups[item.spaceLabel] ??= []).push(item);
    }
    return groups;
  });

  const livePeersCount = computed<number>(() =>
    filteredItems.value.reduce((acc, i) => acc + i.peersOnline, 0)
  );

  async function loadBoards(): Promise<void> {
    loading.value = true;
    error.value = null;
    try {
      const remoteBoards = await adapter.listBoards();
      const mappedRemote = remoteBoards.map(mapBoardMetaToItem);
      const existingNames = new Set(mappedRemote.map((i) => i.name.toLowerCase()));
      const extraSeeds = DEFAULT_SEED_ITEMS.filter(
        (seed) => !existingNames.has(seed.name.toLowerCase())
      ).map((item) => ({ ...item, meta: { ...item.meta } }));
      items.value = [...mappedRemote, ...extraSeeds];
    } catch (err: unknown) {
      error.value = err instanceof Error ? err.message : "Không thể tải danh sách trang.";
    } finally {
      loading.value = false;
    }
  }

  function createBoardItem(
    rawName: string,
    space: SpaceKind,
    targetSpaceLabel?: string
  ): { ok: true; item: WorkspaceBoardItem } | { ok: false; message: string } {
    const validationError = validateBoardName(rawName);
    if (validationError) {
      return { ok: false, message: validationError };
    }
    const trimmed = rawName.trim();
    const fileName = /\.fsd$/i.test(trimmed) ? trimmed : `${trimmed}.fsd`;
    const title = fileName.replace(/\.fsd$/i, "");
    const id = String(Date.now());
    const nowIso = new Date().toISOString();
    const resolvedSpaceLabel =
      space === "solo" ? "Solo (Local)" : targetSpaceLabel?.trim() || "Core";
    const newItem: WorkspaceBoardItem = {
      id,
      name: fileName,
      space,
      spaceLabel: resolvedSpaceLabel,
      role: space === "solo" ? "Local" : "Can edit",
      peersOnline: space === "solo" ? 0 : 1,
      updatedAt: "Vừa tạo",
      meta: {
        id,
        title,
        schemaVersion: 1,
        updatedAt: nowIso,
      } as BoardMeta,
    };
    items.value = [newItem, ...items.value];
    return { ok: true, item: newItem };
  }

  function joinRoomItem(
    rawCode: string,
    displayName: string,
    cursorLabel: string
  ): WorkspaceBoardItem | null {
    const trimmedCode = rawCode.trim();
    if (!trimmedCode) return null;
    const roomSlug = trimmedCode.split("/").filter(Boolean).pop() || trimmedCode;
    const id = String(Date.now());
    const fileName = `${roomSlug.toLowerCase()}.fsd`;
    const newItem: WorkspaceBoardItem = {
      id,
      name: fileName,
      space: "team",
      spaceLabel: roomSlug,
      role: "Can view",
      peersOnline: 2,
      updatedAt: "Vừa kết nối",
      meta: {
        id,
        title: roomSlug,
        schemaVersion: 1,
        updatedAt: new Date().toISOString(),
      } as BoardMeta,
    };
    items.value = [newItem, ...items.value];
    void displayName;
    void cursorLabel;
    return newItem;
  }

  async function deleteBoardItem(boardId: string): Promise<void> {
    if (adapter.deleteBoard) {
      await adapter.deleteBoard(boardId);
    }
    items.value = items.value.filter((item) => item.id !== boardId);
  }

  function updateMemberRole(memberId: string, role: "edit" | "view"): RoomMember | null {
    const target = roomMembers.value.find((m) => m.id === memberId);
    if (!target || target.role === "owner") return null;
    target.role = role;
    target.sub = role === "edit" ? "Đã cấp quyền chỉnh sửa" : "Đang xem · Mặc định";
    return target;
  }

  function kickMember(memberId: string): RoomMember | null {
    const idx = roomMembers.value.findIndex((m) => m.id === memberId && m.role !== "owner");
    if (idx === -1) return null;
    const [removed] = roomMembers.value.splice(idx, 1);
    return removed ?? null;
  }

  return {
    items,
    soloBoards,
    filteredItems,
    groupedTeamItems,
    livePeersCount,
    roomMembers,
    loading,
    error,
    activeFilter,
    activeView,
    searchQuery,
    loadBoards,
    createBoardItem,
    deleteBoardItem,
    joinRoomItem,
    updateMemberRole,
    kickMember,
  };
}
