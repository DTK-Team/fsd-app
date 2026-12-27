import { computed, onBeforeUnmount, onMounted, shallowRef } from "vue";
import type { BoardCommand, BoardDelta, ShapeNode } from "@drawteam/contract";
import type { BackendAdapter, Unsubscribe } from "../adapters/backendAdapter";
import { makeId } from "../lib/canvas/id";
import {
  createMarker,
  isSheetMarker,
  nextTitle,
  orderChanges,
  readSheets,
  sheetNodeIds,
} from "../lib/canvas/sheets";

const SAVE_ERROR_MESSAGE = "Không thể lưu thay đổi của sheet. Vui lòng thử lại.";

/** Danh sách sheet của board và các thao tác trên đó. `adapter` là adapter gốc, thấy mọi sheet. */
export function useSheets(
  adapter: BackendAdapter,
  boardId: string,
  notify: (message: string) => void
) {
  const markers = shallowRef<ReadonlyMap<string, ShapeNode>>(new Map());
  const nodeIds = shallowRef<ReadonlySet<string>>(new Set());
  const ready = shallowRef(false);
  const sheets = computed(() => readSheets(markers.value.values(), nodeIds.value));
  let unsubscribe: Unsubscribe | null = null;
  let closed = false;

  function apply(delta: BoardDelta) {
    if (!delta) return;
    const added = Array.isArray(delta.added) ? delta.added : [];
    const updated = Array.isArray(delta.updated) ? delta.updated : [];
    const removedIds = Array.isArray(delta.removedIds) ? delta.removedIds : [];
    let nextMarkers: Map<string, ShapeNode> | null = null;
    let nextIds: Set<string> | null = null;
    for (const id of removedIds) {
      if (markers.value.has(id)) {
        nextMarkers ??= new Map(markers.value);
        nextMarkers.delete(id);
      }
      if (nodeIds.value.has(id)) {
        nextIds ??= new Set(nodeIds.value);
        nextIds.delete(id);
      }
    }
    for (const node of [...added, ...updated]) {
      if (isSheetMarker(node.id)) {
        const current = (nextMarkers ?? markers.value).get(node.id);
        if (
          !current ||
          current.name !== node.name ||
          current.zIndex !== node.zIndex ||
          current.visible !== node.visible
        ) {
          nextMarkers ??= new Map(markers.value);
          nextMarkers.set(node.id, node);
        }
      } else if (!(nextIds ?? nodeIds.value).has(node.id)) {
        nextIds ??= new Set(nodeIds.value);
        nextIds.add(node.id);
      }
    }
    if (nextMarkers) markers.value = nextMarkers;
    if (nextIds) nodeIds.value = nextIds;
  }

  onMounted(async () => {
    try {
      const { nodes } = await adapter.openBoard(boardId);
      apply({ added: nodes, updated: [], removedIds: [] });
      ready.value = true;
      const stop = await adapter.subscribeDelta(boardId, apply);
      if (closed) stop();
      else unsubscribe = stop;
    } catch (err: unknown) {
      console.error("Không đọc được danh sách sheet:", err); // canvas đã báo lỗi mở board
    }
  });
  onBeforeUnmount(() => {
    closed = true;
    unsubscribe?.();
  });

  async function run(commands: BoardCommand[]): Promise<boolean> {
    try {
      for (const command of commands) await adapter.dispatchCommand(boardId, command);
      return true;
    } catch {
      notify(SAVE_ERROR_MESSAGE);
      return false;
    }
  }

  /** Sheet đầu của file cũ chưa có khối đánh dấu: tạo trước khi đổi tên, đổi thứ tự hay thêm sheet. */
  const missingMarkers = (): BoardCommand[] =>
    sheets.value.flatMap((sheet, order) =>
      sheet.hasMarker
        ? []
        : [{ type: "CreateShape", node: createMarker(sheet.id, sheet.title, order - 1) }]
    );

  /** Trả id sheet mới, null nếu không lưu được. */
  async function add(): Promise<string | null> {
    const id = makeId();
    const last = Math.max(-1, ...[...markers.value.values()].map((marker) => marker.zIndex));
    const node = createMarker(id, nextTitle(sheets.value), last + 1);
    return (await run([...missingMarkers(), { type: "CreateShape", node }])) ? id : null;
  }

  const rename = (sheetId: string, title: string) =>
    run([
      ...missingMarkers(),
      { type: "UpdateProps", id: createMarker(sheetId, title, 0).id, patch: { name: title } },
    ]);

  async function remove(sheetId: string) {
    const ids = sheetNodeIds(sheetId, nodeIds.value);
    // Dấu của các sheet còn lại phải có trước, để sheet cuối cùng không bao giờ biến mất.
    return run([
      ...missingMarkers(),
      { type: "DeleteShapes", ids: [...ids, createMarker(sheetId, "", 0).id] },
    ]);
  }

  /** Đưa sheet tới vị trí `index` trong danh sách. */
  async function move(sheetId: string, index: number) {
    const ids = sheets.value.map((sheet) => sheet.id);
    const from = ids.indexOf(sheetId);
    if (from < 0 || from === index) return;
    ids.splice(from, 1);
    ids.splice(index, 0, sheetId);
    if (!(await run(missingMarkers()))) return;
    await run(
      orderChanges(ids, markers.value).map((change) => ({ type: "ReorderLayer", ...change }))
    );
  }

  const countNodes = (sheetId: string) => sheetNodeIds(sheetId, nodeIds.value).length;

  return { sheets, ready, add, rename, remove, move, countNodes };
}
