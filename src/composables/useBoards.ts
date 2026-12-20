import { ref } from "vue";
import type { BoardMeta } from "@drawteam/contract";
import type { BackendAdapter } from "../adapters/backendAdapter";
import { isPersistedMockAdapter } from "../lib/canvas/persistedMockAdapter";

export interface TeamSpaceFolder {
  id: string;
  name: string;
  joinCode: string;
  role: "edit" | "view";
  boardIds: string[];
}

const TEAM_SPACES_STORAGE_KEY = "fsd.dev.team-spaces";

function isTeamSpaceFolder(value: unknown): value is TeamSpaceFolder {
  const candidate = value as Partial<TeamSpaceFolder> | null;
  return (
    typeof candidate?.id === "string" &&
    typeof candidate.name === "string" &&
    typeof candidate.joinCode === "string" &&
    (candidate.role === "edit" || candidate.role === "view") &&
    Array.isArray(candidate.boardIds)
  );
}

function loadTeamSpaces(): TeamSpaceFolder[] {
  try {
    const raw = localStorage.getItem(TEAM_SPACES_STORAGE_KEY);
    if (!raw) return [];
    const parsed: unknown = JSON.parse(raw);
    return Array.isArray(parsed) ? parsed.filter(isTeamSpaceFolder) : [];
  } catch (err: unknown) {
    console.warn("[useBoards] Không đọc được danh sách TeamSpace từ localStorage.", err);
    return [];
  }
}

function saveTeamSpaces(spaces: TeamSpaceFolder[]): void {
  try {
    localStorage.setItem(TEAM_SPACES_STORAGE_KEY, JSON.stringify(spaces));
  } catch (err: unknown) {
    console.warn("[useBoards] Không lưu được danh sách TeamSpace vào localStorage.", err);
  }
}

export function useBoards(adapter: BackendAdapter) {
  const soloBoards = ref<BoardMeta[]>([]);
  const teamSpaces = ref<TeamSpaceFolder[]>(loadTeamSpaces());
  const loading = ref(false);
  const error = ref<string | null>(null);

  async function loadBoards(): Promise<void> {
    loading.value = true;
    error.value = null;
    try {
      soloBoards.value = await adapter.listBoards();
    } catch (err: unknown) {
      error.value = err instanceof Error ? err.message : "Không thể tải danh sách trang.";
    } finally {
      loading.value = false;
    }
  }

  async function createSoloBoard(title: string): Promise<BoardMeta> {
    if (!isPersistedMockAdapter(adapter)) {
      // TODO(DRA-10): gọi Tauri IPC tạo tệp .fsd thật khi DRA-10 hoàn tất.
      throw new Error("Tạo tệp .fsd cục bộ trên Tauri đang được tích hợp (DRA-10).");
    }
    const meta = await adapter.createBoard(title);
    soloBoards.value = [meta, ...soloBoards.value];
    return meta;
  }

  // TODO(DRA-13): thay bằng luồng tạo TeamSpace P2P + sinh joinCode thật ở Rust/iroh.
  function createTeamSpace(name: string): TeamSpaceFolder {
    const code = Math.random().toString(36).slice(2, 8).toUpperCase();
    const folder: TeamSpaceFolder = {
      id: `space-${crypto.randomUUID().slice(0, 8)}`,
      name: name.trim(),
      joinCode: code,
      role: "edit",
      boardIds: [],
    };
    teamSpaces.value = [folder, ...teamSpaces.value];
    saveTeamSpaces(teamSpaces.value);
    return folder;
  }

  // TODO(DRA-13): thay bằng xác thực joinCode thật trước khi cho phép truy cập TeamSpace.
  function joinTeamSpace(joinCode: string): TeamSpaceFolder {
    const code = joinCode.trim().toUpperCase();
    const folder: TeamSpaceFolder = {
      id: `space-${crypto.randomUUID().slice(0, 8)}`,
      name: `Team Space (${code})`,
      joinCode: code,
      role: "view",
      boardIds: [],
    };
    teamSpaces.value = [folder, ...teamSpaces.value];
    saveTeamSpaces(teamSpaces.value);
    return folder;
  }

  return {
    soloBoards,
    teamSpaces,
    loading,
    error,
    loadBoards,
    createSoloBoard,
    createTeamSpace,
    joinTeamSpace,
  };
}
