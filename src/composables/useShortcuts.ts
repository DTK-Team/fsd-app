import { onBeforeUnmount, onMounted } from "vue";
import { isEditableTarget } from "../lib/canvas/dom";

export interface ShortcutActions {
  copy(): void;
  paste(): void;
  duplicate(): void;
  remove(): void;
  forward(): void;
  backward(): void;
  escape(): void;
}

/** Mod = Ctrl (Windows) hoặc Cmd (macOS). Bỏ qua khi đang gõ hoặc đang compose IME. */
export function useShortcuts(actions: ShortcutActions) {
  function onKeyDown(e: KeyboardEvent) {
    if (e.isComposing || e.keyCode === 229 || isEditableTarget(e.target)) return;
    const mod = e.ctrlKey || e.metaKey;

    if (!mod) {
      if (e.key === "Delete" || e.key === "Backspace") run(e, actions.remove);
      else if (e.key === "Escape") actions.escape();
      return;
    }
    // Bring to Front / Send to Back chưa có phím tắt (chỉ ở menu).
    if (e.shiftKey || e.altKey) return;
    if (e.code === "BracketRight") return run(e, actions.forward);
    if (e.code === "BracketLeft") return run(e, actions.backward);
    if (e.code === "KeyC") run(e, actions.copy);
    else if (e.code === "KeyV") run(e, actions.paste);
    else if (e.code === "KeyD") run(e, actions.duplicate); // chặn "bookmark" của trình duyệt
  }

  function run(e: KeyboardEvent, action: () => void) {
    e.preventDefault();
    action();
  }

  onMounted(() => window.addEventListener("keydown", onKeyDown));
  onBeforeUnmount(() => window.removeEventListener("keydown", onKeyDown));
}
