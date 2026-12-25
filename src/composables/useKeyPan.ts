import { onBeforeUnmount, onMounted } from "vue";
import { isEditableTarget } from "../lib/canvas/dom";
import { isPanKey, panStep } from "../lib/canvas/keyPan";

const FIRST_FRAME = 16; // ms, để bấm thật nhanh vẫn nhích
const IME_BACKSPACE_WINDOW = 600; // ms

/** Giữ W/A/S/D để dời khung nhìn, nhả ra thì dừng. */
export function useKeyPan(scrollBy: (delta: { x: number; y: number }) => void) {
  const held = new Set<string>();
  let rafId = 0;
  let lastFrame = 0;
  let lastKeyAt = -Infinity;

  function tick(now: number) {
    if (held.size === 0) {
      rafId = 0;
      return;
    }
    scrollBy(panStep(held, lastFrame ? now - lastFrame : FIRST_FRAME));
    lastFrame = now;
    rafId = requestAnimationFrame(tick);
  }

  function onKeyDown(e: KeyboardEvent) {
    // Ctrl/Cmd + phím là lệnh khác (Ctrl+D nhân bản); macOS còn không báo nhả phím khi giữ Cmd.
    if (e.ctrlKey || e.metaKey || e.altKey) return held.clear();
    if (!isPanKey(e.code) || e.isComposing || isEditableTarget(e.target)) return;
    e.preventDefault();
    held.add(e.code);
    lastKeyAt = performance.now();
    if (rafId) return;
    lastFrame = 0;
    rafId = requestAnimationFrame(tick);
  }
  const onKeyUp = (e: KeyboardEvent) => void held.delete(e.code);
  const stop = () => held.clear();

  /**
   * Bộ gõ Telex biến "aa", "dd", "aw"… thành chữ có dấu bằng cách tự gửi Backspace.
   * Backspace ngay sau W/A/S/D vì thế không được hiểu là xóa khối.
   */
  const isImeBackspace = () =>
    held.size > 0 || performance.now() - lastKeyAt < IME_BACKSPACE_WINDOW;

  onMounted(() => {
    window.addEventListener("keydown", onKeyDown);
    window.addEventListener("keyup", onKeyUp);
    window.addEventListener("blur", stop);
  });
  onBeforeUnmount(() => {
    window.removeEventListener("keydown", onKeyDown);
    window.removeEventListener("keyup", onKeyUp);
    window.removeEventListener("blur", stop);
    cancelAnimationFrame(rafId);
  });

  return { isImeBackspace };
}
