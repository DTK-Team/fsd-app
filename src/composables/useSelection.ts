import { shallowRef, watch } from "vue";
import type { ShapeNode } from "@fsd/contract";

export function useSelection(
  nodes: { value: Map<string, ShapeNode> },
  /** Khối người khác đang giữ thì không chọn thêm được; khối mình đã chọn trước vẫn giữ. */
  canSelect: (id: string) => boolean = () => true
) {
  const ids = shallowRef<string[]>([]);

  const has = (id: string) => ids.value.includes(id);
  const select = (next: string[]) => {
    ids.value = next.filter((id) => has(id) || canSelect(id));
  };
  const clear = () => {
    if (ids.value.length > 0) ids.value = [];
  };

  // Bỏ id của node đã bị xóa.
  watch(
    () => nodes.value,
    (map) => {
      const alive = ids.value.filter((id) => map.has(id));
      if (alive.length !== ids.value.length) ids.value = alive;
    }
  );

  return { ids, has, select, clear };
}

export type Selection = ReturnType<typeof useSelection>;
