import type { BoardCommand, BoardDelta, BoardSnapshot, ShapeNode } from "@fsd/contract";
import type { BackendAdapter } from "../../adapters/backendAdapter";
import { createNode } from "./defaults";

/*
 * Quy ước tạm (Open-Questions #72): contract có `tabs` nhưng chưa có lệnh để thêm hay vẽ vào một tab,
 * nên mọi sheet nằm chung danh sách `nodes` của board:
 *  - khối của sheet thêm có id "@s:<sheetId>:<id>"; id thường là khối của sheet đầu tiên;
 *  - mỗi sheet có một khối đánh dấu ẩn, id "@sheet:<sheetId>": `name` là tên, `zIndex` là thứ tự.
 */
export const MAIN_SHEET_ID = "main";
export const SHEET_TITLE_MAX = 31;
const MARKER_PREFIX = "@sheet:";
const NODE_PREFIX = "@s:";

export interface Sheet {
  id: string;
  title: string;
  /** false: chưa có khối đánh dấu trong dữ liệu (sheet đầu của file cũ). */
  hasMarker: boolean;
}

const markerId = (sheetId: string) => `${MARKER_PREFIX}${sheetId}`;
export const isSheetMarker = (id: string) => id.startsWith(MARKER_PREFIX);

/** Sheet chứa khối này; null nếu đây là khối đánh dấu. */
export function sheetOf(id: string): string | null {
  if (isSheetMarker(id)) return null;
  if (!id.startsWith(NODE_PREFIX)) return MAIN_SHEET_ID;
  return id.slice(NODE_PREFIX.length).split(":", 1)[0];
}

const toStoredId = (sheetId: string, id: string) =>
  sheetId === MAIN_SHEET_ID ? id : `${NODE_PREFIX}${sheetId}:${id}`;
const toLocalId = (sheetId: string, id: string) =>
  sheetId === MAIN_SHEET_ID ? id : id.slice(toStoredId(sheetId, "").length);

export function createMarker(sheetId: string, title: string, order: number): ShapeNode {
  return {
    ...createNode("rect", { x: 0, y: 0 }, []),
    id: markerId(sheetId),
    name: title,
    zIndex: order,
    visible: false,
    locked: true,
  };
}

/** Danh sách sheet theo thứ tự hiển thị; luôn có ít nhất một sheet. */
export function readSheets(markers: Iterable<ShapeNode>, nodeIds: Iterable<string>): Sheet[] {
  const sheets = [...markers]
    .sort((a, b) => a.zIndex - b.zIndex || (a.id < b.id ? -1 : 1))
    .map(({ id, name }) => ({ id: id.slice(MARKER_PREFIX.length), title: name, hasMarker: true }));
  if (sheets.some((sheet) => sheet.id === MAIN_SHEET_ID)) return sheets;
  // Còn khối của sheet đầu mà mất dấu thì vẫn phải hiện, kẻo người dùng không tới được chúng.
  const hasMainNodes = [...nodeIds].some((id) => sheetOf(id) === MAIN_SHEET_ID);
  if (sheets.length > 0 && !hasMainNodes) return sheets;
  return [{ id: MAIN_SHEET_ID, title: nextTitle(sheets), hasMarker: false }, ...sheets];
}

/** "Sheet N" nhỏ nhất chưa dùng. */
export function nextTitle(sheets: readonly { title: string }[]): string {
  const used = new Set(sheets.map((sheet) => sheet.title.toLowerCase()));
  let n = 1;
  while (used.has(`sheet ${n}`)) n += 1;
  return `Sheet ${n}`;
}

/** Thông báo lỗi nếu tên không dùng được. */
export function validateSheetTitle(
  title: string,
  others: readonly { title: string }[]
): string | null {
  const name = title.trim();
  if (!name) return "Tên sheet không được để trống.";
  if (name.length > SHEET_TITLE_MAX) {
    return `Tên sheet không được vượt quá ${SHEET_TITLE_MAX} ký tự.`;
  }
  const isUsed = others.some((sheet) => sheet.title.toLowerCase() === name.toLowerCase());
  return isUsed ? "Đã có sheet cùng tên." : null;
}

/** Id các khối bị xóa cùng sheet. */
export const sheetNodeIds = (sheetId: string, nodeIds: Iterable<string>): string[] =>
  [...nodeIds].filter((id) => sheetOf(id) === sheetId);

/** Đặt lại thứ tự; chỉ trả các khối đánh dấu phải đổi. */
export function orderChanges(ids: readonly string[], markers: ReadonlyMap<string, ShapeNode>) {
  return ids.flatMap((sheetId, zIndex) => {
    const marker = markers.get(markerId(sheetId));
    return marker && marker.zIndex !== zIndex ? [{ id: marker.id, zIndex }] : [];
  });
}

function mapCommand(command: BoardCommand, toStored: (id: string) => string): BoardCommand {
  switch (command.type) {
    case "CreateShape":
      return { ...command, node: { ...command.node, id: toStored(command.node.id) } };
    case "CreateShapes":
      return {
        ...command,
        nodes: command.nodes.map((node) => ({ ...node, id: toStored(node.id) })),
      };
    case "CommitTransform":
      return {
        ...command,
        transforms: command.transforms.map((item) => ({ ...item, id: toStored(item.id) })),
      };
    case "DeleteShapes":
    case "Group":
      return { ...command, ids: command.ids.map(toStored) };
    case "UpdateProps":
    case "ReorderLayer":
      return { ...command, id: toStored(command.id) };
    case "Ungroup":
      return command;
  }
}

/**
 * Adapter nhìn board như thể chỉ có một sheet: canvas và Property đọc/ghi qua đây nên không cần biết
 * tới các sheet khác. Mọi hàm không liên quan tới khối được chuyển thẳng cho adapter gốc.
 */
export function createSheetView(adapter: BackendAdapter, sheetId: string): BackendAdapter {
  const isMine = (id: string) => sheetOf(id) === sheetId;
  const toStored = (id: string) => toStoredId(sheetId, id);
  const pick = (nodes: ShapeNode[]) =>
    nodes
      .filter((node) => isMine(node.id))
      .map((node) => ({ ...node, id: toLocalId(sheetId, node.id) }));
  const viewSnapshot = (snapshot: BoardSnapshot): BoardSnapshot => ({
    ...snapshot,
    nodes: pick(snapshot.nodes),
  });
  const viewDelta = (delta: BoardDelta): BoardDelta => {
    const added = Array.isArray(delta?.added) ? delta.added : [];
    const updated = Array.isArray(delta?.updated) ? delta.updated : [];
    const removedIds = Array.isArray(delta?.removedIds) ? delta.removedIds : [];
    return {
      ...delta,
      added: pick(added),
      updated: pick(updated),
      removedIds: removedIds.filter(isMine).map((id) => toLocalId(sheetId, id)),
    };
  };

  const overrides: Partial<BackendAdapter> = {
    openBoard: async (boardId) => viewSnapshot(await adapter.openBoard(boardId)),
    dispatchCommand: async (boardId, command) =>
      viewSnapshot(await adapter.dispatchCommand(boardId, mapCommand(command, toStored))),
    subscribeDelta: (boardId, listener) =>
      adapter.subscribeDelta(boardId, (delta) => listener(viewDelta(delta))),
    ...(adapter.dispatchCommandDelta
      ? {
          dispatchCommandDelta: async (boardId: string, command: BoardCommand) =>
            viewDelta(await adapter.dispatchCommandDelta!(boardId, mapCommand(command, toStored))),
        }
      : {}),
  };
  return new Proxy(adapter, {
    get(target, key) {
      if (Object.hasOwn(overrides, key)) return Reflect.get(overrides, key);
      const value: unknown = Reflect.get(target, key);
      return typeof value === "function" ? value.bind(target) : value;
    },
  });
}

const storageKey = (boardId: string) => `fsd.sheet.${boardId}`;

/** Sheet đang mở của từng board (cá nhân, chỉ trên máy này), để F5 không nhảy về sheet đầu. */
export function loadActiveSheet(boardId: string): string {
  try {
    return localStorage.getItem(storageKey(boardId)) || MAIN_SHEET_ID;
  } catch {
    return MAIN_SHEET_ID;
  }
}

export function saveActiveSheet(boardId: string, sheetId: string) {
  try {
    localStorage.setItem(storageKey(boardId), sheetId);
  } catch {
    // localStorage bị chặn/đầy: bỏ qua
  }
}
