import { computed, shallowRef } from "vue";
import type { BoardCommand, BoardDelta, BoardSnapshot, ShapeNode } from "@drawteam/contract";
import type { BackendAdapter, Unsubscribe } from "../adapters/backendAdapter";

function sameNode(a: ShapeNode, b: ShapeNode): boolean {
  return JSON.stringify(a) === JSON.stringify(b);
}

/** State board: Full State lúc mở, sau đó chỉ áp Delta (idempotent, giữ tham chiếu node không đổi). */
export function useBoard(adapter: BackendAdapter, boardId: string) {
  const nodes = shallowRef(new Map<string, ShapeNode>());
  const sorted = computed(() => [...nodes.value.values()].sort((a, b) => a.zIndex - b.zIndex));
  let unsubscribe: Unsubscribe | null = null;

  function applySnapshot(snapshot: BoardSnapshot) {
    nodes.value = new Map(snapshot.nodes.map((node) => [node.id, node]));
  }

  function applyDelta(delta: BoardDelta) {
    if (
      !delta ||
      !Array.isArray(delta.removedIds) ||
      !Array.isArray(delta.added) ||
      !Array.isArray(delta.updated)
    ) {
      void adapter
        .openBoard(boardId)
        .then(applySnapshot)
        .catch(() => undefined);
      return;
    }
    const next = new Map(nodes.value);
    for (const id of delta.removedIds) next.delete(id);
    for (const node of [...delta.added, ...delta.updated]) {
      const current = next.get(node.id);
      if (!current || !sameNode(current, node)) next.set(node.id, node);
    }
    nodes.value = next;
  }

  /** Optimistic: đổi zIndex ngay trước khi lệnh về tới backend. */
  function patchZIndex(changes: { id: string; zIndex: number }[]) {
    const next = new Map(nodes.value);
    for (const { id, zIndex } of changes) {
      const node = next.get(id);
      if (node) next.set(id, { ...node, zIndex });
    }
    nodes.value = next;
  }

  /** Optimistic: đổi vài trường của khối ngay trên màn hình trước khi lệnh về tới backend. */
  function patchNodes(changes: Map<string, Partial<ShapeNode>>) {
    const next = new Map(nodes.value);
    for (const [id, change] of changes) {
      const node = next.get(id);
      if (node) next.set(id, { ...node, ...change });
    }
    nodes.value = next;
  }

  async function open() {
    close();
    applySnapshot(await adapter.openBoard(boardId));
    unsubscribe = await adapter.subscribeDelta(boardId, applyDelta);
  }

  function close() {
    unsubscribe?.();
    unsubscribe = null;
  }

  async function dispatch(command: BoardCommand) {
    const snapshot = await adapter.dispatchCommand(boardId, command);
    if (snapshot) applySnapshot(snapshot);
  }

  return { nodes, sorted, open, close, dispatch, patchZIndex, patchNodes };
}

export type Board = ReturnType<typeof useBoard>;
