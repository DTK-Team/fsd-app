import { onBeforeUnmount, watch, type Ref } from "vue";

/** Đóng popup khi bấm ra ngoài `root` hoặc nhấn Esc (Esc không lọt xuống phím tắt của canvas). */
export function useDismiss(open: Ref<boolean>, root: Ref<HTMLElement | null>, close: () => void) {
  function onPointerDown(e: PointerEvent) {
    if (!root.value?.contains(e.target as Node | null)) close();
  }
  function onKeyDown(e: KeyboardEvent) {
    if (e.key !== "Escape") return;
    e.stopPropagation();
    close();
  }
  function unlisten() {
    window.removeEventListener("pointerdown", onPointerDown, true);
    window.removeEventListener("keydown", onKeyDown, true);
  }
  watch(open, (isOpen) => {
    unlisten();
    if (!isOpen) return;
    window.addEventListener("pointerdown", onPointerDown, true);
    window.addEventListener("keydown", onKeyDown, true);
  });
  onBeforeUnmount(unlisten);
}
