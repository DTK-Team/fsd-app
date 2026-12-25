import { computed, ref } from "vue";
import type { BlockPreset } from "../lib/canvas/blocks/parts";
import { getBlock } from "../lib/canvas/library";
import { assignSlot, parseSlots, quickKeyLabel } from "../lib/canvas/quickBar";

// Cá nhân, dùng chung cho mọi board trên máy này.
const STORAGE_KEY = "fsd.quick-bar";
const COLLAPSED_KEY = "fsd.quick-bar.collapsed";

function load(): string[] {
  try {
    return parseSlots(localStorage.getItem(STORAGE_KEY), (id) => Boolean(getBlock(id)));
  } catch {
    return []; // localStorage bị chặn: thanh vẫn dùng được, chỉ không được nhớ
  }
}

function loadCollapsed(): boolean {
  try {
    return localStorage.getItem(COLLAPSED_KEY) === "1";
  } catch {
    return false;
  }
}

function store(key: string, value: string) {
  try {
    localStorage.setItem(key, value);
  } catch {
    // bị chặn/đầy: bỏ qua
  }
}

/** Các khối người dùng ghim lên thanh dọc cạnh canvas. */
export function useQuickBar(notify: (message: string) => void) {
  const ids = ref<readonly string[]>(load());
  const blocks = computed(() =>
    ids.value.map((id) => getBlock(id)).filter((block): block is BlockPreset => Boolean(block))
  );

  function save(next: readonly string[]) {
    ids.value = next;
    store(STORAGE_KEY, JSON.stringify(next));
  }

  function assign(index: number | null, blockId: string) {
    if (!getBlock(blockId)) return;
    const next = assignSlot(ids.value, index, blockId);
    if (next !== ids.value) return save(next);
    const at = ids.value.indexOf(blockId);
    if (index === null && at >= 0) notify(`Khối này đã có ở phím ${quickKeyLabel(at)}.`);
  }

  const remove = (index: number) => save(ids.value.filter((_, i) => i !== index));

  /** Thu gọn chỉ ẩn các ô; phím 1…9, 0 vẫn dùng được. */
  const collapsed = ref(loadCollapsed());
  function toggleCollapsed() {
    collapsed.value = !collapsed.value;
    store(COLLAPSED_KEY, collapsed.value ? "1" : "0");
  }

  return { blocks, assign, remove, collapsed, toggleCollapsed };
}
