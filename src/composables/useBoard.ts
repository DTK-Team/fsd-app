import { computed, shallowRef } from "vue";
import type { BoardCommand, BoardDelta, BoardSnapshot, ShapeNode } from "@fsd/contract";
import type { BackendAdapter, Unsubscribe } from "../adapters/backendAdapter";
import { sameShapeNode } from "../lib/canvas/cull";

/** State board: Full State lúc mở, sau đó chỉ áp Delta (idempotent, giữ tham chiếu node không đổi). */
export function useBoard(adapter: BackendAdapter, boardId: string) {
  const nodes = shallowRef(new Map<string, ShapeNode>());
  const sorted = computed(() => [...nodes.value.values()].sort((a, b) => a.zIndex - b.zIndex));
  let unsubscribe: Unsubscribe | null = null;
  let pendingDeltas: BoardDelta[] = [];
  let flushRafId = 0;

  function cancelPendingFlush() {
    if (flushRafId) {
      cancelAnimationFrame(flushRafId);
      flushRafId = 0;
    }
    pendingDeltas = [];
  }

  function applySnapshot(snapshot: BoardSnapshot) {
    cancelPendingFlush();
    const prev = nodes.value;
    if (prev.size === 0) {
      nodes.value = new Map(snapshot.nodes.map((node) => [node.id, node]));
      return;
    }
    // Preserve untouched node references so Vue/Konva skips re-rendering unchanged shapes.
    let changed = prev.size !== snapshot.nodes.length;
    const next = new Map<string, ShapeNode>();
    for (let i = 0; i < snapshot.nodes.length; i += 1) {
      const incoming = snapshot.nodes[i];
      const existing = prev.get(incoming.id);
      if (existing && sameShapeNode(existing, incoming)) {
        next.set(incoming.id, existing);
      } else {
        next.set(incoming.id, incoming);
        changed = true;
      }
    }
    if (changed) {
      nodes.value = next;
    }
  }

  function applyDeltaBatch(batch: BoardDelta[]) {
    let next: Map<string, ShapeNode> | null = null;
    for (let b = 0; b < batch.length; b += 1) {
      const delta = batch[b];
      for (let i = 0; i < delta.removedIds.length; i += 1) {
        const id = delta.removedIds[i];
        const currentMap = next ?? nodes.value;
        if (currentMap.has(id)) {
          next ??= new Map(nodes.value);
          next.delete(id);
        }
      }
      for (let i = 0; i < delta.added.length; i += 1) {
        const node = delta.added[i];
        const currentMap = next ?? nodes.value;
        const current = currentMap.get(node.id);
        if (!current || (current !== node && !sameShapeNode(current, node))) {
          next ??= new Map(nodes.value);
          next.set(node.id, node);
        }
      }
      for (let i = 0; i < delta.updated.length; i += 1) {
        const node = delta.updated[i];
        const currentMap = next ?? nodes.value;
        const current = currentMap.get(node.id);
        if (!current || (current !== node && !sameShapeNode(current, node))) {
          next ??= new Map(nodes.value);
          next.set(node.id, node);
        }
      }
    }
    if (next) nodes.value = next;
  }

  function flushDeltas() {
    flushRafId = 0;
    if (pendingDeltas.length === 0) return;
    const batch = pendingDeltas;
    pendingDeltas = [];
    applyDeltaBatch(batch);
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
    if (delta.removedIds.length === 0 && delta.added.length === 0 && delta.updated.length === 0) {
      return;
    }
    pendingDeltas.push(delta);
    if (!flushRafId) {
      flushRafId = requestAnimationFrame(flushDeltas);
    }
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
    cancelPendingFlush();
    unsubscribe?.();
    unsubscribe = null;
  }

  async function dispatch(command: BoardCommand) {
    if (adapter.dispatchCommandDelta) {
      const delta = await adapter.dispatchCommandDelta(boardId, command);
      if (
        delta &&
        (delta.added.length > 0 || delta.updated.length > 0 || delta.removedIds.length > 0)
      ) {
        applyDeltaBatch([delta]);
      }
      return;
    }
    const snapshot = await adapter.dispatchCommand(boardId, command);
    if (snapshot) applySnapshot(snapshot);
  }

  return { nodes, sorted, open, close, dispatch, patchZIndex, patchNodes };
}

export type Board = ReturnType<typeof useBoard>;
