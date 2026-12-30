import { computed, shallowRef, watch, type Ref } from "vue";
import type { ShapeNode } from "@fsd/contract";
import { frameHolding, frameOfNodes } from "../lib/canvas/frameScope";

/**
 * Khối trong frame chỉ thao tác được sau khi nhấp đúp vào frame đó; chưa vào thì bấm đâu
 * trong frame cũng là bấm chính frame.
 */
export function useFrameScope(
  nodes: () => Map<string, ShapeNode>,
  selectedIds: Readonly<Ref<readonly string[]>>
) {
  const entered = shallowRef<string | null>(null);
  const frameOf = computed(() => frameOfNodes(nodes().values()));

  // Chọn từ bảng Lớp, khối mới tạo hay vừa dán nằm trong frame thì vào luôn frame đó.
  watch(selectedIds, (ids) => {
    if (ids.length > 0) entered.value = frameHolding(ids, frameOf.value);
  });

  /** Khối chưa bấm trúng được. */
  const isSealed = (id: string) => {
    const frame = frameOf.value.get(id);
    return frame !== undefined && frame !== entered.value;
  };
  /** Thuộc phạm vi đang thao tác: trong frame đã vào, hoặc ngoài mọi frame. */
  const isInScope = (id: string) =>
    entered.value ? frameOf.value.get(id) === entered.value : !frameOf.value.has(id);

  return { entered, isSealed, isInScope };
}
