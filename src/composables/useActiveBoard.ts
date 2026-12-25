import { onMounted, ref, watch } from "vue";
import { toast } from "vue-sonner";
import type { BoardMeta } from "@drawteam/contract";
import type { BackendAdapter } from "../adapters/backendAdapter";

const STORAGE_KEY = "fsd.active-board";

// sessionStorage: F5 thì còn, đóng hẳn app thì lần sau vẫn bắt đầu từ Trang chủ.
function readSavedId(): string | null {
  try {
    return sessionStorage.getItem(STORAGE_KEY);
  } catch {
    return null; // bị chặn: chỉ là không nhớ được board đang mở
  }
}

function saveId(id: string | null) {
  try {
    if (id) sessionStorage.setItem(STORAGE_KEY, id);
    else sessionStorage.removeItem(STORAGE_KEY);
  } catch {
    // Bị chặn/đầy: bỏ qua, app vẫn chạy bình thường.
  }
}

/** Board đang mở; tải lại trang (F5) thì mở lại đúng board đó thay vì về Trang chủ. */
export function useActiveBoard(adapter: BackendAdapter) {
  const activeBoard = ref<BoardMeta | null>(null);

  onMounted(async () => {
    const id = readSavedId();
    if (!id) return;
    try {
      const { meta } = await adapter.openBoard(id);
      activeBoard.value ??= meta;
    } catch (err: unknown) {
      console.error("Không mở lại được board trước đó:", err);
      saveId(null);
      toast.info("Không mở lại được board trước đó.");
    }
  });

  watch(activeBoard, (board) => saveId(board?.id ?? null));

  return activeBoard;
}
