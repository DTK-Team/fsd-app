import { shallowRef, watch } from "vue";
import type { ShapeNode } from "@drawteam/contract";

export function useSelection(nodes: { value: Map<string, ShapeNode> }) {
  const ids = shallowRef<string[]>([]);

  const has = (id: string) => ids.value.includes(id);
  const select = (next: string[]) => {
    ids.value = next;
  };
  const clear = () => {
    if (ids.value.length > 0) ids.value = [];
  };
  const toggle = (id: string) => {
    ids.value = has(id) ? ids.value.filter((item) => item !== id) : [...ids.value, id];
  };

  // Bỏ id của node đã bị xóa.
  watch(
    () => nodes.value,
    (map) => {
      const alive = ids.value.filter((id) => map.has(id));
      if (alive.length !== ids.value.length) ids.value = alive;
    }
  );

  return { ids, has, select, clear, toggle };
}

export type Selection = ReturnType<typeof useSelection>;
