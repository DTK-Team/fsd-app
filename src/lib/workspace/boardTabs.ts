export const BOARD_TABS_STORAGE_KEY = "fsd.workspace.boardTabs";

export interface BoardTabEntry {
  id: string;
  title: string;
  order: number;
}

type BoardTabsMap = Record<string, BoardTabEntry[]>;

function readMap(): BoardTabsMap {
  try {
    const raw = localStorage.getItem(BOARD_TABS_STORAGE_KEY);
    if (!raw) return {};
    const parsed: unknown = JSON.parse(raw);
    return parsed && typeof parsed === "object" ? (parsed as BoardTabsMap) : {};
  } catch {
    return {};
  }
}

function writeMap(map: BoardTabsMap): void {
  try {
    localStorage.setItem(BOARD_TABS_STORAGE_KEY, JSON.stringify(map));
  } catch {
    // Bỏ qua khi localStorage bị chặn hoặc đầy.
  }
}

function defaultTabs(boardId: string): BoardTabEntry[] {
  return [{ id: boardId, title: "Trang 1", order: 0 }];
}

function normalizeTabs(boardId: string, raw: BoardTabEntry[] | undefined): BoardTabEntry[] {
  if (!Array.isArray(raw) || raw.length === 0) {
    return defaultTabs(boardId);
  }
  const seen = new Set<string>();
  const cleaned: BoardTabEntry[] = [];
  for (const entry of raw) {
    if (!entry || typeof entry.id !== "string" || !entry.id.trim() || seen.has(entry.id)) {
      continue;
    }
    seen.add(entry.id);
    cleaned.push({
      id: entry.id,
      title: typeof entry.title === "string" && entry.title.trim() ? entry.title.trim() : "Trang",
      order: typeof entry.order === "number" ? entry.order : cleaned.length,
    });
  }
  if (cleaned.length === 0) {
    return defaultTabs(boardId);
  }
  return cleaned.sort((a, b) => a.order - b.order).map((entry, idx) => ({ ...entry, order: idx }));
}

export function getBoardTabs(boardId: string): BoardTabEntry[] {
  const map = readMap();
  return normalizeTabs(boardId, map[boardId]);
}

export function getChildTabIds(): Set<string> {
  const map = readMap();
  const childIds = new Set<string>();
  for (const [boardId, list] of Object.entries(map)) {
    if (!Array.isArray(list)) continue;
    for (const entry of list) {
      if (entry && typeof entry.id === "string" && entry.id !== boardId) {
        childIds.add(entry.id);
      }
    }
  }
  return childIds;
}

export function nextDefaultTabTitle(existingTabs: readonly BoardTabEntry[]): string {
  const taken = new Set(existingTabs.map((t) => t.title.trim().toLowerCase()));
  let index = existingTabs.length + 1;
  while (taken.has(`trang ${index}`)) {
    index += 1;
  }
  return `Trang ${index}`;
}

export function addBoardTab(
  boardId: string,
  requestedTitle?: string
): { tab: BoardTabEntry; tabs: BoardTabEntry[] } {
  const map = readMap();
  const current = normalizeTabs(boardId, map[boardId]);
  const title = requestedTitle?.trim() || nextDefaultTabTitle(current);
  const rand = Math.random().toString(36).slice(2, 6);
  const tab: BoardTabEntry = {
    id: `${boardId}-t${Date.now()}-${rand}`,
    title,
    order: current.length,
  };
  const next = [...current, tab];
  map[boardId] = next;
  writeMap(map);
  return { tab, tabs: next };
}

export function renameBoardTab(boardId: string, tabId: string, title: string): BoardTabEntry[] {
  const clean = title.trim();
  const map = readMap();
  const current = normalizeTabs(boardId, map[boardId]);
  if (!clean) return current;
  const next = current.map((tab) => (tab.id === tabId ? { ...tab, title: clean } : tab));
  map[boardId] = next;
  writeMap(map);
  return next;
}

export function removeBoardTab(boardId: string, tabId: string): BoardTabEntry[] {
  const map = readMap();
  const current = normalizeTabs(boardId, map[boardId]);
  if (current.length <= 1) return current;
  const next = current
    .filter((tab) => tab.id !== tabId)
    .map((tab, idx) => ({ ...tab, order: idx }));
  map[boardId] = next;
  writeMap(map);
  return next;
}

export function clearBoardTabs(boardId: string): string[] {
  const map = readMap();
  const current = map[boardId];
  const childIds = Array.isArray(current)
    ? current.filter((t) => t && typeof t.id === "string" && t.id !== boardId).map((t) => t.id)
    : [];
  if (boardId in map) {
    delete map[boardId];
    writeMap(map);
  }
  return childIds;
}

export function setBoardTabs(boardId: string, tabs: BoardTabEntry[]): BoardTabEntry[] {
  const map = readMap();
  const next = normalizeTabs(boardId, tabs);
  map[boardId] = next;
  writeMap(map);
  return next;
}
