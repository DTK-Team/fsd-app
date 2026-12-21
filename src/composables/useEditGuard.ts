import { onBeforeUnmount, ref } from "vue";
import { READ_ONLY_MESSAGE } from "../lib/canvas/tokens";

const TOAST_DURATION_MS = 3000;

/** Chặn thao tác ghi khi `canEdit=false` (FR-05) và hiện toast nguyên văn từ Error-Messages. */
export function useEditGuard(canEdit: () => boolean) {
  const toast = ref<string | null>(null);
  let timer: ReturnType<typeof setTimeout> | undefined;

  function notify(message: string) {
    toast.value = message;
    clearTimeout(timer);
    timer = setTimeout(() => (toast.value = null), TOAST_DURATION_MS);
  }

  /** true nếu được ghi; false (kèm toast) nếu chỉ xem. */
  function ensureCanEdit(): boolean {
    if (canEdit()) return true;
    notify(READ_ONLY_MESSAGE);
    return false;
  }

  onBeforeUnmount(() => clearTimeout(timer));
  return { toast, notify, ensureCanEdit };
}
